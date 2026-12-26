//! How far particles jump on screen when a step of the ring ends, and how much
//! their drawn speed changes from one frame to the next, in slow motion
//! (research/notes/slow-motion.md).
//!
//! ```text
//! slow_motion N [CASE]     jumps, for all cases or those that contain CASE
//! slow_motion cost N...    milliseconds, the quick way and this one
//! slow_motion patch        jumps in the ring patch
//! slow_motion frames METHOD FILE    a moon in the ring, for slow-motion.py
//! ```
//!
//! Every particle's drawn place is read back at the last frames of a step and the
//! first ones of the next. Lengths are in units of the starting moon's orbit, and
//! in pixels of a 1920 × 1080 image in the viewer's starting view and ten times
//! closer, at the moon. Particles outside the image do not count. The last two
//! numbers are how many particles take the tint of a close pass in one frame at
//! most, and in one step.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, MoonMove};
use cosmos_core::run4::{MoonState, TracerMethod};
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::patch::{Patch, Setup, scatter_start, side};
use cosmos_gpu::ring_session::{GpuRing, LARGE_RING};
use cosmos_reference::moons::Moon;
use std::f64::consts::TAU;
use std::time::Instant;

/// Moon periods a second, as after a click on the slow end of the slider, and
/// frames a second.
const SPEED: f64 = 0.03;
const FPS: f64 = 60.0;

/// The viewer's camera, `closer` times closer than at the start, looking at `at`.
struct Camera {
    eye: Vec3,
    axes: [Vec3; 3],
    scale: f64,
}

impl Camera {
    fn new(at: Vec3, closer: f64) -> Self {
        let (yaw, pitch, distance) = (-0.6f64, 0.52f64, 2.7 / closer);
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        let back = Vec3::new(cp * cy, cp * sy, sp);
        let ahead = -back;
        let right = ahead.cross(Vec3::new(0.0, 0.0, 1.0));
        let right = right / right.norm();
        Self {
            eye: at + back * distance,
            axes: [right, right.cross(ahead), ahead],
            scale: 540.0 / 19f64.to_radians().tan(),
        }
    }

    /// Where `p` is in the image, if it is in it.
    fn see(&self, p: Vec3) -> Option<[f64; 2]> {
        let d = p - self.eye;
        let far = d.dot(self.axes[2]);
        let [x, y] = [0, 1].map(|k| d.dot(self.axes[k]) / far * self.scale);
        (far > 0.0 && x.abs() < 960.0 && y.abs() < 540.0).then_some([x, y])
    }
}

/// The viewer's starting view of a large ring, `tau` after the present step.
fn home(tau: f64) -> View {
    let c = Camera::new(Vec3::ZERO, 1.0);
    let mut m = [0.0f32; 16];
    let rows = [
        (c.axes[0], c.scale / 960.0),
        (c.axes[1], c.scale / 540.0),
        (c.axes[2], 1.0),
        (c.axes[2], 1.0),
    ];
    for (k, (axis, scale)) in rows.into_iter().enumerate() {
        let far = -c.eye.dot(axis) * scale;
        for (l, x) in [axis.x, axis.y, axis.z].into_iter().enumerate() {
            m[4 * l + k] = (x * scale) as f32;
        }
        m[12 + k] = far as f32;
    }
    View {
        view_proj: m,
        eye: [c.eye.x, c.eye.y, c.eye.z].map(|x| x as f32),
        planet_radius: 0.3,
        moon_radius: 0.0,
        tau,
        size: (1920, 1080),
        radial: false,
        gain: 100.0,
    }
}

/// Every particle as it is drawn `tau` after the present step, and how many are
/// tinted.
fn shown(ring: &GpuRing, tau: f64) -> (Vec<Vec3>, usize) {
    let place = |p: &[f32; 4]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
    ring.sim.fly_to(ring.client(), tau);
    let tinted = |v: &[[f32; 4]]| v.iter().filter(|v| v[3] > 0.0).count();
    if let Some((p, v)) = ring.sim.read_shown(ring.client(), tau) {
        return (p.iter().map(place).collect(), tinted(&v));
    }
    // As the sprites' shader and `compact::spot` move them.
    let (p, v) = ring.sim.read_outputs(ring.client());
    let tinted = tinted(&v);
    let each = p.iter().zip(&v).map(|(p, v)| {
        let (p, v) = (place(p), place(v));
        let (s, c) = ((p.x * v.y - p.y * v.x) / p.norm2() * tau).sin_cos();
        Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z)
    });
    (each.collect(), tinted)
}

/// The largest of many, the one that a thousandth is above, and how many of them
/// are above 1.
#[derive(Default)]
struct Many(Vec<f64>);

impl Many {
    fn text(&mut self) -> String {
        if self.0.is_empty() {
            return format!("{:>8} {:>8} {:>7}", "-", "-", "-");
        }
        self.0.sort_by(f64::total_cmp);
        let n = self.0.len();
        let above = n - self.0.partition_point(|x| *x <= 1.0);
        format!(
            "{:8.3} {:8.3} {:6.2}%",
            self.0[n - 1],
            self.0[n - 1 - n / 1000],
            100.0 * above as f64 / n as f64
        )
    }
}

/// What was seen over some steps.
#[derive(Default)]
struct Seen {
    /// How far particles jump when a step ends, in orbits of the starting moon.
    far: f64,
    /// The same in pixels in both views, and how much their speed changes from
    /// frame to frame, in pixels a frame.
    jump: [Many; 2],
    turn: [Many; 2],
    /// Particles that take the tint in one frame, and in a step.
    tint: [usize; 2],
}

/// Watch the next step and the start of the one after it.
fn watch(ring: &mut GpuRing, seen: &mut Seen) {
    let dt = ring.sim.dt;
    let frame = SPEED * TAU / FPS;
    // Just before the step ends. The last bit of it would be too late.
    let end = dt * (1.0 - 1e-6);
    let start = shown(ring, 0.0).1;
    let before = [end - 2.0 * frame, end - frame, end].map(|t| shown(ring, t));
    let hit = ring.sim.read_tilts(ring.client());
    let moon = ring.sim.shown_moons(end)[0].r;
    ring.advance(1).unwrap();
    let hit = hit.zip(ring.sim.read_tilts(ring.client()));
    let after = [0.0, frame].map(|t| shown(ring, t));
    let marks = [before[0].1, before[1].1, after[0].1, after[1].1];
    let more = marks.windows(2).map(|w| w[1].saturating_sub(w[0]));
    seen.tint[0] = seen.tint[0].max(more.max().unwrap());
    seen.tint[1] = seen.tint[1].max(after[0].1.saturating_sub(start));
    let (before, after) = (before.map(|x| x.0), after.map(|x| x.0));

    // Ten times closer to the moon, or to the ring where that is outside.
    let to = moon * (moon.norm().clamp(0.55, 0.85) / moon.norm());
    let views = [Camera::new(Vec3::ZERO, 1.0), Camera::new(to, 10.0)];
    for i in 0..ring.sim.n {
        let jump = (after[0][i] - before[2][i]).norm();
        // Neither what is lost nor what splashes just now, which has to turn.
        let splashes = hit.as_ref().is_some_and(|(a, b)| a[i] != b[i]);
        if !jump.is_finite() || after[0][i].norm() > 100.0 || splashes {
            continue;
        }
        for (k, view) in views.iter().enumerate() {
            let at = |p: &[Vec<Vec3>], j: usize| view.see(p[j][i]);
            let all = [
                at(&before, 0),
                at(&before, 1),
                at(&before, 2),
                at(&after, 0),
                at(&after, 1),
            ];
            let [Some(a), Some(b), Some(c), Some(d), Some(e)] = all else {
                continue;
            };
            if k == 0 {
                seen.far = seen.far.max(jump);
            }
            let less = |p: [f64; 2], q: [f64; 2]| [p[0] - q[0], p[1] - q[1]];
            let long = |p: [f64; 2]| p[0].hypot(p[1]);
            seen.jump[k].0.push(long(less(d, c)));
            // The frame in which the step ends shows the ring at its end.
            let ways = [less(b, a), less(d, b), less(e, d)];
            let turns = [less(ways[1], ways[0]), less(ways[2], ways[1])];
            seen.turn[k].0.push(long(turns[0]).max(long(turns[1])));
        }
    }
}

fn thrown(id: u32, gm: f64, turn: f64) -> Moon {
    let (s, c) = (turn * TAU).sin_cos();
    let mut m = Moon::circular(id, gm, Vec3::new(0.95 * c, 0.95 * s, 0.0), 1.0);
    m.v += m.r * (-0.28 / 0.95);
    m
}

/// A ring at its start, as large as the viewer has it.
fn new_ring(ctx: &GpuContext, n: usize, method: TracerMethod) -> GpuRing {
    let (h, sc) = Header::ring_scenario(7, n as u64).unwrap();
    let factor = ENCOUNTER_HILL_FACTOR;
    let ring = match n <= LARGE_RING {
        true => GpuRing::plain(ctx, &sc, h.dt, factor, None),
        false => GpuRing::compact(ctx, &sc, h.dt, factor, CHUNK),
    };
    let mut ring = ring.unwrap();
    ring.set_method(method).unwrap();
    ring
}

/// Let `moons` go into the ring.
fn throw(ring: &mut GpuRing, moons: &[Moon], method: TracerMethod) {
    match (moons, method) {
        ([], _) => {}
        ([m], TracerMethod::AboutMoons) => {
            ring.set_moon_mass(m.gm).unwrap();
            let push = [-0.28, 0.0];
            let moved = MoonMove::thrown(0, [m.r.x, m.r.y], push, m.gm);
            ring.move_moon(&moved).unwrap();
        }
        _ => {
            let states: Vec<MoonState> = moons.iter().map(Moon::state).collect();
            ring.start_moons(&states).unwrap();
        }
    }
}

/// Milliseconds from the first command to an idle card, for a frame between two
/// steps and for one with a step in it. Drawing sprites comes on top of that.
fn cost(ctx: &GpuContext, n: usize) {
    let sync = || cubecl::future::block_on(ctx.client.sync()).expect("sync");
    println!("{n} particles, ms: least and median of 30");
    println!(
        "{:22} | {:^15} | {:^15} | {:^15} | {:^15}",
        "", "frame, quick", "frame, fine", "step, quick", "step, fine"
    );
    let eight: Vec<Moon> = (0..8).map(|k| thrown(k, 1e-6, k as f64 / 8.0)).collect();
    for (name, moons, method) in [
        ("untouched", vec![], TracerMethod::Kicks),
        ("solid, 8 moons", eight.clone(), TracerMethod::Solid),
        ("about, 8 moons", eight, TracerMethod::AboutMoons),
        ("solid", vec![thrown(0, 1e-5, 0.0)], TracerMethod::Solid),
        (
            "about",
            vec![thrown(0, 1e-5, 0.0)],
            TracerMethod::AboutMoons,
        ),
        ("kicks", vec![thrown(0, 1e-5, 0.0)], TracerMethod::Kicks),
    ] {
        let mut ring = new_ring(ctx, n, method);
        throw(&mut ring, &moons, method);
        ring.advance(6).unwrap();
        let mut ms = [const { Vec::new() }; 4];
        for round in 0..32 {
            for (k, list) in ms.iter_mut().enumerate() {
                ring.sim.draw_finely(k % 2 == 1);
                let tau = ring.sim.dt * (0.1 + 0.02 * round as f64);
                sync();
                let t = Instant::now();
                if k >= 2 {
                    ring.sim.want_image(home(tau));
                    ring.advance(1).unwrap();
                }
                if ring.sim.image(&ctx.client, home(tau)).is_none() {
                    ring.sim.sprites(&ctx.client, tau);
                }
                sync();
                // The first rounds compile the kernels.
                if round >= 2 {
                    list.push(t.elapsed().as_secs_f64() * 1e3);
                }
            }
        }
        let each = ms.each_mut().map(|v| {
            v.sort_by(f64::total_cmp);
            format!("{:7.2} {:7.2}", v[0], v[v.len() / 2])
        });
        println!("{name:22} | {}", each.join(" | "));
    }
    replay(ctx, n);
}

/// The same for a replay of a run that was recorded in batches of eight steps, with
/// and without the copy that goes ahead: a frame between two steps, one in which the
/// copy takes a step, and one in which the ring takes the batch and the copy starts
/// again from there.
fn replay(ctx: &GpuContext, n: usize) {
    let sync = || cubecl::future::block_on(ctx.client.sync()).expect("sync");
    println!(
        "{:22} | {:^15} | {:^15} | {:^15}",
        "a replay", "between steps", "with a step", "after a batch"
    );
    for (name, method) in [
        ("solid", TracerMethod::Solid),
        ("about", TracerMethod::AboutMoons),
    ] {
        for ahead in [false, true] {
            let mut ring = new_ring(ctx, n, method);
            throw(&mut ring, &[thrown(0, 1e-5, 0.0)], method);
            ring.sim.go_ahead(ahead);
            ring.advance(6).unwrap();
            let mut ms = [const { Vec::new() }; 3];
            for round in 0..14 {
                for frame in 0..16 {
                    // Without the copy solid moons wait, and others go round.
                    let tau = ring.sim.dt * (0.25 + 0.5 * frame as f64);
                    ring.sim.draw_finely(ahead);
                    sync();
                    let t = Instant::now();
                    if frame == 0 {
                        ring.advance_batches(&[8], true).unwrap();
                    }
                    if ring.sim.image(&ctx.client, home(tau)).is_none() {
                        ring.sim.sprites(&ctx.client, tau);
                    }
                    sync();
                    let kind = if frame == 0 { 2 } else { 1 - frame % 2 };
                    if round > 1 {
                        ms[kind].push(t.elapsed().as_secs_f64() * 1e3);
                    }
                }
            }
            let each = ms.each_mut().map(|v| {
                v.sort_by(f64::total_cmp);
                format!("{:7.2} {:7.2}", v[0], v[v.len() / 2])
            });
            let how = if ahead { "with the copy" } else { "without" };
            println!("{:22} | {}", format!("{name}, {how}"), each.join(" | "));
        }
    }
}

/// How far ring particles that collide jump when a step ends, in their radii.
fn patch(ctx: &GpuContext) {
    let client = &ctx.client;
    for (hill, n) in [(0.0, 60_000), (0.81, 60_000)] {
        let setup = Setup {
            size: side(n, 0.5),
            steps: 500,
            restitution: 0.5,
            measure: false,
            hill,
            contacts: true,
            push: 10.0,
        };
        let (pos, vel) = scatter_start(n, setup.size, hill, 7);
        let size = setup.size as f32;
        let mut patch = Patch::new(client, setup, &pos, &vel).unwrap();
        // By particle number: the order in memory changes with every step.
        let read = |patch: &mut Patch, ahead: f64| {
            let shown = patch.shown(client, ahead);
            let all = client.read_one(shown.pos).unwrap();
            let words = all
                .as_chunks::<4>()
                .0
                .iter()
                .map(|w| f32::from_le_bytes(*w));
            let words: Vec<f32> = words.collect();
            let mut of = vec![[0.0f32; 3]; n];
            for p in words.as_chunks::<4>().0 {
                of[p[3] as usize] = [p[0], p[1], p[2]];
            }
            of
        };
        let (mut jumps, mut goes) = (Many::default(), Many::default());
        for k in 0..300 {
            if k >= 250 {
                let dt = patch.dt();
                let start = read(&mut patch, 0.0);
                let end = read(&mut patch, dt * (1.0 - 1e-6));
                patch.step(client);
                let next = read(&mut patch, 0.0);
                for i in 0..n {
                    let far = |a: [f32; 3], b: [f32; 3]| {
                        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                        d.map(|x| x as f64)
                    };
                    let d = far(next[i], end[i]);
                    // One that crosses an edge comes in at the other side.
                    if d[0].hypot(d[1]) < 0.25 * size as f64 {
                        jumps.0.push(d[0].hypot(d[1]).hypot(d[2]));
                        let d = far(end[i], start[i]);
                        goes.0.push(d[0].hypot(d[1]).hypot(d[2]));
                    }
                }
            } else {
                patch.step(client);
            }
        }
        println!("patch of {n}, Hill ratio {hill}, in radii: largest, a thousandth above, above 1");
        println!("  jump when a step ends  {}", jumps.text());
        println!("  way in a step          {}", goes.text());
    }
}

/// Frames of a moon that is thrown through a ring of a million, for
/// research/notes/slow-motion.py: for each one the number of particles near the
/// moon, and for each of those how far it is out from the moon, how far ahead, its
/// height, whether it is tinted, and which one it is, as f32.
fn frames(ctx: &GpuContext, how: &str, file: &str) {
    let method = match how {
        "solid" => TracerMethod::Solid,
        "about" => TracerMethod::AboutMoons,
        _ => TracerMethod::Kicks,
    };
    let moons = [thrown(0, 1e-5, 0.0)];
    let mut ring = new_ring(ctx, 1_000_000, method);
    throw(&mut ring, &moons, method);
    ring.sim.draw_finely(true);
    ring.advance(7).unwrap();
    let (dt, frame) = (ring.sim.dt, SPEED * TAU / FPS);
    let mut all: Vec<u8> = Vec::new();
    let mut tau = 0.4 * dt;
    for _ in 0..200 {
        tau += frame;
        if tau >= dt {
            tau -= dt;
            ring.advance(1).unwrap();
        }
        let moon = ring.sim.shown_moons(tau)[0].r;
        let out = moon / moon.norm();
        let ahead = Vec3::new(-out.y, out.x, 0.0);
        let hues: Vec<f32> = match ring.sim.read_shown(ring.client(), tau) {
            Some((_, v)) => v.iter().map(|v| v[3]).collect(),
            None => {
                let (_, v) = ring.sim.read_outputs(ring.client());
                v.iter().map(|v| v[3]).collect()
            }
        };
        let places = shown(&ring, tau).0;
        let near = places
            .iter()
            .zip(hues)
            .enumerate()
            .filter_map(|(i, (p, hue))| {
                let d = *p - moon;
                (d.norm() < 0.2).then(|| {
                    [
                        d.dot(out) as f32,
                        d.dot(ahead) as f32,
                        d.z as f32,
                        hue,
                        i as f32,
                    ]
                })
            });
        let near: Vec<[f32; 5]> = near.collect();
        all.extend((near.len() as u32).to_le_bytes());
        all.extend(near.iter().flatten().flat_map(|x| x.to_le_bytes()));
    }
    std::fs::write(file, all).expect("write the frames");
}

fn main() {
    let ctx = GpuContext::new().expect("a graphics card");
    let mut args = std::env::args().skip(1).peekable();
    let what = args.next_if(|a| ["cost", "patch", "frames"].contains(&a.as_str()));
    match what.as_deref() {
        Some("cost") => {
            return args.for_each(|n| cost(&ctx, n.parse().expect("how many")));
        }
        Some("frames") => {
            let (how, file) = (args.next(), args.next());
            return frames(&ctx, &how.expect("a method"), &file.expect("a file"));
        }
        Some(_) => return patch(&ctx),
        None => {}
    }
    let n: usize = args
        .next()
        .map_or(1_000_000, |a| a.parse().expect("how many"));
    let only = args.next();

    println!("{n} particles, {SPEED} periods a second, {FPS} frames a second");
    println!(
        "a step lasts {:.0} frames",
        new_ring(&ctx, 1000, TracerMethod::Kicks).sim.dt / (SPEED * TAU / FPS)
    );
    println!("largest, a thousandth above, share above 1 pixel (or pixel a frame)");
    println!(
        "{:34} {:>9} | {:^25} | {:^25} | {:^25} | {:^25} | tinted",
        "", "jump", "jump, px", "10 times closer", "speed change, px/frame", "10 times closer"
    );
    let heavy = 3e-4;
    let two = vec![thrown(0, 1e-5, 0.0), thrown(1, 3e-5, 0.03)];
    let cases: [(&str, Vec<Moon>); 4] = [
        ("untouched", vec![]),
        ("one thrown", vec![thrown(0, 1e-5, 0.0)]),
        ("heavy thrown", vec![thrown(0, heavy, 0.0)]),
        ("two thrown", two),
    ];
    let methods = [
        ("solid", TracerMethod::Solid),
        ("spray", TracerMethod::Solid),
        ("about", TracerMethod::AboutMoons),
        ("kicks", TracerMethod::Kicks),
    ];
    for (name, moons) in &cases {
        for (how, method) in methods {
            if only
                .as_ref()
                .is_some_and(|o| !format!("{name}, {how}").contains(o))
            {
                continue;
            }
            // Before a moon is touched all three are the same.
            if moons.is_empty() && how != "kicks" {
                continue;
            }
            let mut ring = new_ring(&ctx, n, method);
            ring.sim.draw_finely(true);
            // While they go through the ring, and three periods later.
            let mut parts = vec![("", 1, 12), (", later", 105, 2)];
            if moons.is_empty() {
                parts = vec![("", 392, 2)];
            }
            throw(&mut ring, moons, method);
            if how == "spray" {
                ring.sim.set_density(0.1).unwrap();
            }
            for (when, skip, steps) in parts {
                if skip > 0 {
                    ring.advance(skip).unwrap();
                }
                let mut seen = Seen::default();
                (0..steps).for_each(|_| watch(&mut ring, &mut seen));
                let [a, b] = &mut seen.jump;
                let [c, d] = &mut seen.turn;
                println!(
                    "{:34} {:9.1e} | {} | {} | {} | {} | {} {}",
                    format!("{name}, {how}{when}"),
                    seen.far,
                    a.text(),
                    b.text(),
                    c.text(),
                    d.text(),
                    seen.tint[0],
                    seen.tint[1]
                );
            }
        }
    }
}
