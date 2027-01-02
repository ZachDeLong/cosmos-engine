//! How fast pieces and pictures go together, without a window: the same work as in one, each
//! picture as soon as the card has room for it.
//!
//! `cargo run --release -p cosmos-crash --example ceiling -- OUT.csv [key=value ...]`:
//! pieces=, width=, height=, theta=, quick=1 (the pull leaf by leaf; off=, wide=,
//! late=: `Quick`), seconds=, skip= (seconds
//! that do not count), budget= (ms of the card for a picture).
//! Where it begins: apart=1.008 (the worlds as they were made, this many times the distance at
//! which they touch), or from=STATE.bin time= (a state of the same case, and its time after the
//! touch), or nothing: at rest first, as in the window.
//! keep=FOLDER at=0,1.5,7: no measurement, goes there and keeps the states.
//! shot=NAME.png: the last picture. parts=1: what each part of a picture takes (waits for the
//! card each time, so the pictures a second mean nothing). kernels=1: of a round too.
//! paused=1: nothing moves, to compare pictures of the same state.
//! frames=N: so many pictures in place of seconds, each 1/60 s on by the clock.
//! far=, round=, above=, right=: where the eye is, in place of where it goes by itself. 0:5,60:8 goes
//! from one to the next by the seconds of the clock on the wall. sun=: where the light is from.
//! record=FILE.mkv: every picture goes into a film, one after the other. When each of them was
//! there is in OUT.csv (`real`, and `film` is 1), so the film alone says nothing of how fast it
//! was. every=1.5: only one picture in so many seconds goes into it.

use cosmos_crash::crash::CLASSIC;
use cosmos_crash::keep;
use cosmos_crash::live::{Pull, Run, THETA, budget};
use cosmos_crash::scene::Marks;
use cosmos_crash::stuff::Stuff;
use cosmos_gas::card::Card;
use cosmos_gas::film::save;
use cosmos_gas::gas::Quick;
use std::collections::VecDeque;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Instant;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;

/// A number, or what `0:5,60:8` is at this second.
fn along(text: &str, x: f64) -> f64 {
    let one = |t: &str| t.parse::<f64>().expect("a number");
    let all: Vec<(f64, f64)> = (text.split(','))
        .map(|p| match p.split_once(':') {
            Some((a, b)) => (one(a), one(b)),
            None => (0.0, one(p)),
        })
        .collect();
    let k = all.partition_point(|p| p.0 <= x);
    if k == 0 || k == all.len() {
        return all[k.min(all.len() - 1)].1;
    }
    let (a, b) = (all[k - 1], all[k]);
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

fn part(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn picture(card: &Card, to: &wgpu::Texture, size: (u32, u32)) -> Vec<u8> {
    let row = (size.0 * 4).next_multiple_of(256);
    let copy = card.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shot"),
        size: u64::from(row * size.1),
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = card.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        to.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &copy,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        to.size(),
    );
    card.queue.submit([encoder.finish()]);
    let mut pixels = vec![];
    for line in card.read(&[&copy])[0].chunks(row as usize) {
        for p in line[..size.0 as usize * 4].as_chunks::<4>().0 {
            pixels.extend([p[2], p[1], p[0], 255]);
        }
    }
    pixels
}

/// The pictures as they come, on their way to ffmpeg: read some pictures later, so that the card
/// is not waited for.
struct Tape {
    free: Vec<wgpu::Buffer>,
    under_way: VecDeque<(wgpu::Buffer, Arc<AtomicBool>)>,
    to: SyncSender<Vec<u8>>,
    writes: std::thread::JoinHandle<()>,
    ffmpeg: Child,
}

impl Tape {
    fn new(card: &Card, path: &str, size: (u32, u32)) -> Result<Self, String> {
        assert!(
            (size.0 * 4).is_multiple_of(256),
            "a width that needs no gaps"
        );
        let free = (0..8)
            .map(|_| {
                card.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("tape"),
                    size: u64::from(size.0 * size.1 * 4),
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let wide = format!("{}x{}", size.0, size.1);
        let mut ffmpeg = Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "bgra",
            ])
            .args(["-s", &wide, "-r", "60", "-i", "-"])
            .args(["-c:v", "libx264", "-preset", "ultrafast", "-crf", "10"])
            .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv"])
            .args(["-colorspace", "bt709", "-color_primaries", "bt709"])
            .args(["-color_trc", "bt709", "-pix_fmt", "yuv420p", path])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        let mut pipe = ffmpeg.stdin.take().expect("it was asked for");
        let (to, from) = sync_channel::<Vec<u8>>(60);
        let writes = std::thread::spawn(move || {
            for picture in from {
                pipe.write_all(&picture).expect("ffmpeg takes it");
            }
        });
        Ok(Self {
            free,
            under_way: VecDeque::new(),
            to,
            writes,
            ffmpeg,
        })
    }

    fn room(&mut self, card: &Card) -> wgpu::Buffer {
        self.take(card, false);
        while self.free.is_empty() {
            self.take(card, true);
        }
        self.free.pop().expect("one is free")
    }

    /// Those that are there, in their order.
    fn take(&mut self, card: &Card, wait: bool) {
        let _ = card.device.poll(wgpu::PollType::Poll);
        while let Some((_, there)) = self.under_way.front() {
            if !there.load(Ordering::Acquire) {
                if wait {
                    std::thread::yield_now();
                }
                return;
            }
            let (b, _) = self.under_way.pop_front().expect("seen above");
            let own = b.slice(..).get_mapped_range().expect("mapped").to_vec();
            b.unmap();
            self.free.push(b);
            self.to.send(own).expect("ffmpeg lives");
        }
    }

    fn sent(&mut self, b: wgpu::Buffer) {
        let there = Arc::new(AtomicBool::new(false));
        let tell = there.clone();
        b.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            r.expect("the picture can be read");
            tell.store(true, Ordering::Release);
        });
        self.under_way.push_back((b, there));
    }

    fn end(mut self, card: &Card) -> Result<(), String> {
        while !self.under_way.is_empty() {
            self.take(card, true);
        }
        drop(self.to);
        self.writes.join().map_err(|_| "the film broke off")?;
        let how = self.ffmpeg.wait().map_err(|e| e.to_string())?;
        how.success().then_some(()).ok_or("ffmpeg failed".into())
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("where to?")?;
    let keys: HashMap<&str, &str> = (args[1..].iter())
        .filter_map(|a| a.split_once('='))
        .collect();
    let key = |k: &str, own: f64| keys.get(k).map_or(own, |v| v.parse().expect("a number"));
    let many = key("pieces", 1e6) as usize;
    let size = (key("width", 1920.0) as u32, key("height", 1080.0) as u32);
    let pull = Pull {
        theta: key("theta", THETA),
        quick: (key("quick", 0.0) > 0.5).then(|| Quick {
            off: key("off", 3e-3) as f32,
            wide: key("wide", 5e-3) as f32,
            late: key("late", 0.0) as f32,
            ..Default::default()
        }),
    };
    let card = Card::new()?;
    let began = Instant::now();
    let mut run = Run::new(&card, &CLASSIC, many, Stuff::Tables, pull, FORMAT);
    println!(
        "{}, {} pieces, {pull:?}, made in {:.1} s",
        card.adapter.get_info().name,
        run.first.0.pieces.len(),
        began.elapsed().as_secs_f64()
    );
    if let Some(from) = keys.get("from") {
        let state = keep::load(from)?;
        run.start_unrested(&card, cosmos_crash::live::APART);
        run.go_on(&card, &state, run.before + key("time", 0.0));
    } else if keys.contains_key("apart") {
        run.start_unrested(&card, key("apart", 1.008));
    } else {
        run.start_now(&card);
        println!("at rest after {:.1} s", began.elapsed().as_secs_f64());
    }
    if let Some(folder) = keys.get("keep") {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        for at in keys.get("at").copied().unwrap_or("0").split(',') {
            let time: f64 = at.parse().expect("a number");
            let before = run.done;
            let t = Instant::now();
            let rounds = run.go(&card, run.before + time);
            let (heap, done) = run.state(&card);
            let path = format!("{folder}/{many}-at{at}.bin");
            keep::save(&path, &heap)?;
            println!(
                "{path}: {:.4} after the touch, {:.1} s for {:.3} units, {rounds} rounds",
                done - run.before,
                t.elapsed().as_secs_f64(),
                done - before
            );
        }
        return Ok(());
    }
    run.pace.budget = key("budget", budget(many));
    run.paused = key("paused", 0.0) > 0.5;
    let parts = key("parts", 0.0) > 0.5;
    if parts {
        run.scene.marks = Some(Marks::new(&card));
        run.pace.waits = true;
    }
    let to = card.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("out"),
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
    let view = to.create_view(&Default::default());
    card.wait();
    let mut tape = match keys.get("record") {
        Some(path) => Some(Tape::new(&card, path, size)?),
        None => None,
    };
    let (seconds, skip) = (key("seconds", 20.0), key("skip", 5.0));
    let frames = key("frames", 0.0) as usize;
    let (every, mut due) = (key("every", 1e-9), 0.0);
    if keys.contains_key("sun") {
        run.style.sun.0 = key("sun", 0.0);
    }
    let path = |k: &str, own: f64, at: f64| keys.get(k).map_or(own, |v| along(v, at));
    let mut rows =
        String::from("real,dt,touched,done,rounds,sorts,gas,picture,really,dense,pull,push,film\n");
    let mut of: BTreeMap<&'static str, Vec<f64>> = BTreeMap::new();
    let (mut all, mut gas, mut draw) = (vec![], vec![], vec![]);
    let (mut first, mut rounds) = (None, 0u32);
    let began = Instant::now();
    let mut last = began;
    let mut k = 0;
    loop {
        let now = Instant::now();
        let (real, dt) = ((now - began).as_secs_f64(), (now - last).as_secs_f64());
        last = now;
        let over = if frames > 0 {
            k >= frames
        } else {
            real >= seconds + skip
        };
        if over {
            break;
        }
        let step = if frames > 0 { 1.0 / 60.0 } else { dt };
        if keys.contains_key("far") {
            run.led = false;
            run.eye.far = path("far", 5.0, real);
            run.eye.above = path("above", 25.0, real);
            run.eye.round = path("round", 0.0, real);
            run.eye.aside.0 = path("right", 0.0, real);
        }
        // The first ones come while the seconds that do not count go by.
        let films = tape.is_some() && real >= due;
        if films {
            due = (real / every).floor() * every + every;
        }
        let room = tape.as_mut().filter(|_| films).map(|t| t.room(&card));
        run.frame(&card, step, &view, size, |encoder| {
            if let Some(b) = &room {
                encoder.copy_texture_to_buffer(
                    to.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: b,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(size.0 * 4),
                            rows_per_image: None,
                        },
                    },
                    to.size(),
                );
            }
        });
        if let (Some(t), Some(b)) = (&mut tape, room) {
            t.sent(b);
        }
        let seen = run.pace.last;
        let _ = writeln!(
            rows,
            "{real:.5},{:.4},{:.6},{:.6},{},{},{:.4},{:.4},{:.4},{},{},{},{}",
            dt * 1e3,
            run.touched(),
            run.done - run.before,
            seen.rounds,
            seen.sorts,
            seen.gas,
            seen.picture,
            run.really,
            seen.bunches[0],
            seen.bunches[1],
            seen.bunches[2],
            u8::from(films)
        );
        if real >= skip || frames > 0 {
            if first.is_none() {
                first = Some((real, run.done, run.time));
            } else {
                all.push(dt * 1e3);
            }
            gas.push(seen.gas);
            draw.push(seen.picture);
            rounds += seen.rounds;
            if let Some(m) = &run.scene.marks {
                let mut own: BTreeMap<&'static str, (f64, u32)> = BTreeMap::new();
                for (name, ms) in m.read(&card) {
                    // Both of these come twice: what the eye sees, and the lamp.
                    let e = own.entry(name).or_default();
                    e.0 += ms;
                    e.1 += 1;
                }
                for (name, (ms, _)) in own {
                    of.entry(name).or_default().push(ms);
                }
            }
        }
        k += 1;
    }
    if let Some(t) = tape {
        t.end(&card)?;
    }
    let (real, done, time) = first.ok_or("no pictures")?;
    let real = (last - began).as_secs_f64() - real;
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len() as f64;
    let fps = 1e3 / mean(&all);
    all.sort_by(f64::total_cmp);
    // The slowest one of a hundred, all together.
    let low = 1e3 / mean(&all[all.len() - (all.len() / 100).max(1)..]);
    let awake = run.done - done;
    println!(
        "RESULT,{many},{:.3},{fps:.2},{low:.2},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.6},{:.6},{:.2},{:.3}",
        run.touched(),
        part(&all, 0.5),
        part(&all, 0.95),
        part(&all, 0.99),
        part(&all, 1.0),
        mean(&gas),
        mean(&draw),
        awake / real,
        (run.time - time) / real,
        f64::from(rounds) / real,
        run.really
    );
    println!(
        "  pieces, touched, fps, low fps, median, p95, p99, longest, gas ms, picture ms, units a second, shown units a second, rounds a second, of the clock asked for"
    );
    for (name, ms) in &of {
        println!("  {name}: {:.3} ms", mean(ms));
    }
    if key("kernels", 0.0) > 0.5 {
        let t = run.gas.timed(&card, 32);
        let line: Vec<String> = t.iter().map(|(n, t)| format!("{n} {t:.3}")).collect();
        println!("  ms a round: {}", line.join(", "));
    }
    std::fs::write(out, rows).map_err(|e| e.to_string())?;
    if let Some(name) = keys.get("shot") {
        save(name, size, &picture(&card, &to, size))?;
    }
    Ok(())
}
