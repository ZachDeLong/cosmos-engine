//! The ring the game starts with, in pictures without a window: the same places before and
//! after a change (research/notes/opening-ring-light.md), and what they cost.
//!
//! ```text
//! COSMOS_PICTURES=FOLDER COSMOS_PARTICLES=50000000 COSMOS_SIZE=2560x1440 \
//!   cargo test --release -p cosmos-viewer pictures_of_the_first_ring -- --ignored --nocapture
//! ```
//!
//! `COSMOS_VIEWS=a,b` takes only some of them. With `COSMOS_TIMES=1` each is drawn over and
//! over while the ring stands still, with `COSMOS_BARE=1` the particles' counters are written
//! beside each, and with `COSMOS_SHIMMER=1` there are eight more pictures of each, the camera
//! turned a quarter of a pixel farther in each. `COSMOS_MOVING=8` adds as many pictures, the
//! ring a sixtieth of a second farther in each. The views `calm` and `stirred` are the second
//! opening before and after its moon has been at work, from one place.
//!
//! `the_first_opening_at_its_moments` plays the first opening as a film of it does and keeps the
//! pictures at `COSMOS_AT=1.6,2.0` seconds, with where its moons are on them. With
//! `COSMOS_BARE=1` the particles' places are written beside each, with `COSMOS_TIMES=1` each is
//! timed, and with `COSMOS_STEPS=8` as many pictures follow each, a sixtieth of a second apart.

use crate::camera::{Camera, Pose};
use crate::hud::Display;
use crate::opening::{Guide, OPENINGS};
use crate::render::thrown::{self, Own};
use crate::render::{Renderer, RingSource, impact};
use crate::sim::Clock;
use crate::{PLANET_DISC, bench, light_view, patch_draw, ring_frame, test_gpu};
use cosmos_gpu::GpuContext;
use cosmos_gpu::render::SharedAllocation;
use glam::Vec3;
use std::path::{Path, PathBuf};
use std::time::Instant;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

struct Set {
    ctx: &'static GpuContext,
    renderer: Renderer,
    target: wgpu::Texture,
    size: (u32, u32),
    clock: Clock,
    display: Display,
    camera: Camera,
}

impl Set {
    /// The ring as it is now, drawn as `draw_scene` does it for the window.
    fn draw(&mut self, save: Option<&Path>) {
        let (ctx, size) = (self.ctx, self.size);
        let (clock, d) = (&self.clock, &self.display);
        let (tau, sim) = (clock.tau(), clock.sim());
        let sprites = sim.sprites(&ctx.client, tau);
        let at = sprites.as_ref().map_or(tau, |s| s.tau);
        let frame = ring_frame(&self.camera, d, clock.n, size, 1.0, at);
        let moons = self.own(tau);
        let r = &mut self.renderer;
        (r.theme, r.tint, r.turn) = (d.theme, d.tint, self.camera.turn);
        let then = sim.shown_impacts(tau);
        let marks = then.as_ref().map(|m| thrown::marks(m, tau));
        let grey = [0.78, 0.78, 0.80];
        let mut discs = vec![([0.0; 3], PLANET_DISC, [0.50, 0.46, 0.41])];
        discs.extend(
            moons
                .iter()
                .map(|o| (o.at.as_vec3().to_array(), o.radius as f32, grey)),
        );
        r.set_discs(&ctx.queue, &discs);
        let speeds = thrown::speeds(&moons, &sim.shown_moons(tau));
        r.set_flows(&ctx.queue, &speeds, sim.time() + tau);
        r.set_moons(&moons, &marks.unwrap_or_default());
        let hits = then.map_or(vec![], |m| impact::scene(&m, tau));
        let mut around = impact::Around {
            sun: r.sun(),
            balls: vec![([0.0; 3], PLANET_DISC, [0.60, 0.48, 0.32])],
        };
        let lit = |o: &Own| (o.at.as_vec3().to_array(), o.radius as f32, [0.42; 3]);
        around.balls.extend(moons.iter().map(lit));
        r.impacts.set(hits, around);
        let image = sim.image(&ctx.client, light_view(&self.camera, d, size, tau, false));
        let handles = match (image, sprites) {
            (Some(image), _) => vec![image],
            (None, Some(s)) => vec![s.pos, s.vel],
            (None, None) => vec![sim.out_pos.clone(), sim.out_vel.clone()],
        };
        let shared = |h| SharedAllocation::of_handle(ctx, h);
        let shared: Vec<_> = handles.iter().map(shared).collect();
        let bytes = sim.n as u64 * 16;
        let light = size.0 as u64 * size.1 as u64 * 8;
        let ring = match &shared[..] {
            [pos, vel] => {
                RingSource::Sprites([pos.binding(bytes), vel.binding(bytes)], sim.n as u32)
            }
            all => RingSource::Light(all[0].binding(light), sim.n as u32),
        };
        let view = self.target.create_view(&Default::default());
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let (device, queue) = (&ctx.device, &ctx.queue);
        r.splashes = sim.splashes();
        r.encode(device, queue, &mut enc, &view, size, &frame, ring, false);
        let shot = save.map(|_| bench::encode_capture(device, &mut enc, &self.target));
        let index = queue.submit([enc.finish()]);
        let wait = wgpu::PollType::Wait {
            submission_index: Some(index),
            timeout: None,
        };
        device.poll(wait).expect("poll");
        r.after_submit();
        if let Some((path, shot)) = save.zip(shot) {
            bench::save_capture(device, shot, path, FORMAT);
        }
    }

    /// The moons as the window draws them, two that have just met still as two.
    fn own(&self, tau: f64) -> Vec<Own> {
        let sim = self.clock.sim();
        let mut own: Vec<Own> = sim.shown_moons(tau).iter().map(Own::of).collect();
        if let Some(then) = sim.shown_impacts(tau) {
            thrown::sink(&mut own, &then, tau);
        }
        let mut faces = thrown::Faces::default();
        faces.read(1, self.clock.run.events());
        faces.put_on(&mut own);
        own
    }

    /// `turns` of the ring's own moon, without a picture.
    fn go_on(&mut self, turns: f64) {
        let round = std::f64::consts::TAU / (1.0f64 + 1e-5).sqrt();
        let steps = (turns * round / self.clock.dt()).round() as u64;
        for k in 0..steps / 4 {
            self.clock.step(4);
            if k.is_multiple_of(4) {
                let _ = cubecl::future::block_on(self.ctx.client.sync());
            }
        }
        assert!(self.clock.error.is_none(), "{:?}", self.clock.error);
    }

    fn play(&mut self, seconds: f64) {
        self.clock.paused = false;
        for _ in 0..(seconds * 60.0) as usize {
            let budget = self.clock.plan(1.0 / 60.0);
            self.clock.step(budget);
            let _ = cubecl::future::block_on(self.ctx.client.sync());
        }
        assert!(self.clock.error.is_none(), "{:?}", self.clock.error);
        self.clock.paused = true;
    }

    /// `eye` and what it looks at, from the planet's middle.
    fn stand(&mut self, eye: Vec3, to: Vec3) {
        let back = (eye - to).normalize();
        let pose = Pose {
            target: to,
            yaw: back.y.atan2(back.x),
            pitch: back.z.asin(),
            distance: (eye - to).length(),
        };
        (self.camera.now, self.camera.goal) = (pose, pose);
    }

    fn moon(&self) -> Vec3 {
        let moons = self.clock.sim().shown_moons(self.clock.tau());
        let m = moons.first().expect("a moon").r;
        Vec3::new(m.x as f32, m.y as f32, m.z as f32)
    }
}

/// `out` from the planet's middle and `high` over the ring, `round` degrees from the Sun.
fn place(out: f32, high: f32, round: f32) -> Vec3 {
    let sun = (-0.95f32).atan2(0.03);
    let (s, c) = (sun + round.to_radians()).sin_cos();
    Vec3::new(out * c, out * s, high)
}

/// Around the planet, `up` degrees over the ring.
fn around(distance: f32, up: f32, round: f32) -> Vec3 {
    let (s, c) = up.to_radians().sin_cos();
    place(distance * c, distance * s, round)
}

/// The views of a stage, by name: where the eye is and what it looks at.
fn views(set: &Set, stage: &str) -> Vec<(String, Vec3, Vec3)> {
    let o = Vec3::ZERO;
    let mut all = match stage {
        "even" => vec![
            ("far", around(2.7, 30.0, 54.0), o),
            ("low", place(1.02, 0.05, 25.0), place(0.70, 0.0, 62.0)),
            ("against", around(1.75, 5.0, 178.0), o),
            ("dark", around(2.5, -22.0, 140.0), o),
        ],
        "calm" | "stirred" => vec![
            ("far", around(2.3, 26.0, 75.0), o),
            ("near", around(1.45, 24.0, 40.0), place(0.45, 0.0, 40.0)),
        ],
        "hit" => {
            let m = set.moon();
            let side = Vec3::new(m.y, -m.x, 0.0).normalize();
            let near = m.normalize() * 0.55 + side * 0.35 + Vec3::Z * 0.22;
            vec![("moon", m + near, m), ("far", around(2.3, 25.0, 40.0), o)]
        }
        _ => {
            let m = set.moon();
            let side = Vec3::new(m.y, -m.x, 0.0).normalize();
            let near = m.normalize() * 0.45 + side * 0.3 + Vec3::Z * 0.35;
            let low = m * 1.25 + side * 0.65;
            vec![
                ("moon", m + near, m * 0.95),
                ("far", around(2.3, 38.0, 40.0), o),
                ("against", around(2.0, 14.0, 160.0), o),
                ("dark", around(2.0, -24.0, 60.0), o),
                ("low", low + Vec3::Z * 0.06, m),
            ]
        }
    };
    if stage == "even" {
        // Where a start without a choice begins, by the Sun and not by its moon.
        all.push(("start", around(1.45, 9.0, 20.0), place(0.35, 0.0, 60.0)));
    }
    let named = |(name, eye, to)| (format!("{stage}-{name}"), eye, to);
    all.into_iter().map(named).collect()
}

#[test]
#[ignore = "to look at"]
fn pictures_of_the_first_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let var = |name: &str| std::env::var(name).ok();
    let folder = PathBuf::from(var("COSMOS_PICTURES").expect("a folder"));
    let many = var("COSMOS_PARTICLES").map_or(1_000_000, |n| n.parse().unwrap());
    let size = var("COSMOS_SIZE").map_or((2560, 1440), |s| {
        let (w, h) = s.split_once('x').expect("as 2560x1440");
        (w.parse().unwrap(), h.parse().unwrap())
    });
    let wanted = var("COSMOS_VIEWS");
    let wants = |name: &str| {
        let some = wanted.as_ref();
        some.is_none_or(|w| w.split(',').any(|w| name.starts_with(w)))
    };
    // Whether any picture of a stage is wanted.
    let reaches = |stage: &str| {
        let some = wanted.as_ref();
        some.is_none_or(|w| {
            w.split(',')
                .any(|w| w.starts_with(stage) || stage.starts_with(w))
        })
    };
    println!("{}, {many} particles, {size:?}", ctx.adapter_summary());
    // Another ring that is as even, with other chance in it.
    let seed = var("COSMOS_SEED").map_or(crate::SEED, |s| s.parse().unwrap());
    let run = |preset| {
        let mut clock = Clock::new(ctx, many, seed, None, None, preset).unwrap();
        clock.slow.on = false;
        clock
    };
    let mut set = Set {
        ctx,
        renderer: Renderer::new(&ctx.device, &ctx.queue, FORMAT),
        target: patch_draw::make_texture(&ctx.device, "picture", size, 1, FORMAT),
        size,
        clock: run(0),
        display: Display::default(),
        camera: Camera::new(),
    };
    let show = |set: &mut Set, stage: &str| {
        for (name, eye, to) in views(set, stage) {
            // The colours that mark particles, from afar.
            let modes = match (stage, name.ends_with("far")) {
                ("wake" | "spiral20", true) => vec!["", "-T", "-M"],
                _ => vec![""],
            };
            for mode in modes {
                let name = format!("{name}{mode}");
                if !wants(&name) {
                    continue;
                }
                set.display.tint = mode == "-T";
                set.display.color_mode = (mode == "-M") as u32;
                set.stand(eye, to);
                // The moons' maps.
                for _ in 0..40 {
                    set.draw(None);
                    set.camera.now.distance *= 1.000_001;
                }
                set.draw(Some(&folder.join(format!("{name}.png"))));
                if stage != "even" && stage != "calm" {
                    let (m, fov) = (set.moon(), set.camera.fov_y);
                    let radius = Own::of(&set.clock.sim().shown_moons(set.clock.tau())[0]).radius;
                    let all = format!("{eye} {to} {m} {radius} {fov}").replace(['[', ']', ','], "");
                    std::fs::write(folder.join(format!("{name}.txt")), all).unwrap();
                }
                if var("COSMOS_BARE").is_some() {
                    let light = light_view(&set.camera, &set.display, size, set.clock.tau(), false);
                    if let Some(image) = set.clock.sim().image(&ctx.client, light) {
                        let bytes = ctx.client.read_one(image).unwrap();
                        std::fs::write(folder.join(format!("{name}.u32")), &bytes[..]).unwrap();
                    }
                    // Of a small ring, or of any, where each particle is.
                    let bytes = ctx
                        .client
                        .read_one(set.clock.sim().out_pos.clone())
                        .unwrap();
                    std::fs::write(folder.join(format!("{stage}.pos")), &bytes[..]).unwrap();
                }
                if let Some(n) = var("COSMOS_MOVING") {
                    let n: usize = n.parse().unwrap();
                    // As fast as in the second opening.
                    set.clock.speed = 0.05;
                    for k in 1..=n {
                        set.play(1.0 / 60.0);
                        set.draw(Some(&folder.join(format!("{name}-m{k}.png"))));
                    }
                }
                if var("COSMOS_SHIMMER").is_some() {
                    let pixel = 2.0 * (0.5 * set.camera.fov_y).tan() / size.1 as f32;
                    let across = (to - eye).cross(Vec3::Z).normalize();
                    for k in 1..=8 {
                        let by = across * ((to - eye).length() * pixel * 0.25 * k as f32);
                        set.stand(eye, to + by);
                        set.draw(Some(&folder.join(format!("{name}-{k}.png"))));
                    }
                }
                if var("COSMOS_TIMES").is_some() {
                    let mut all: Vec<f64> = (0..200)
                        .map(|k| {
                            // Otherwise the counters of the last picture would do.
                            set.camera.now.distance *= if k % 2 == 0 { 1.000_01 } else { 0.999_99 };
                            let begun = Instant::now();
                            set.draw(None);
                            let idle = ctx.device.poll(wgpu::PollType::wait_indefinitely());
                            idle.expect("poll");
                            begun.elapsed().as_secs_f64() * 1e3
                        })
                        .collect();
                    all.sort_by(f64::total_cmp);
                    let pass = set.renderer.gpu_render_ms.unwrap_or(0.0);
                    println!(
                        "{name:<18} median {:>6.2} ms, 95% {:>6.2}, longest {:>6.2}; scene and tone {pass:.2}",
                        all[100], all[190], all[199]
                    );
                } else {
                    println!("{name}");
                }
            }
        }
        (set.display.tint, set.display.color_mode) = (false, 0);
    };
    set.clock.paused = true;
    show(&mut set, "even");
    if reaches("hit") {
        // The start without a choice, up to where its moon has gone through the ring.
        assert!(set.clock.want_solid(ctx, true), "{:?}", set.clock.error);
        OPENINGS[0].begin(ctx, &mut set.clock);
        set.play(6.5);
        show(&mut set, "hit");
    }
    if ["calm", "stirred"].iter().any(|s| reaches(s)) {
        set.clock = run(0);
        assert!(set.clock.want_solid(ctx, true), "{:?}", set.clock.error);
        set.clock.paused = true;
        show(&mut set, "calm");
        OPENINGS[1].begin(ctx, &mut set.clock);
        set.clock.paused = true;
        show(&mut set, "stirred");
    }
    if ["wake", "spiral20", "spiral100"].iter().any(|s| reaches(s)) {
        set.clock = run(2);
        set.clock.plan(0.0);
        // Its turn takes 0.7^1.5 of the ring's own moon's.
        let turn = 0.7f64.powf(1.5);
        set.go_on(0.8 * turn);
        set.clock.paused = true;
        show(&mut set, "wake");
        if reaches("spiral") {
            set.go_on(19.2 * turn);
            show(&mut set, "spiral20");
        }
        if reaches("spiral100") {
            set.go_on(80.0 * turn);
            show(&mut set, "spiral100");
        }
    }
}

#[test]
#[ignore = "to look at"]
fn the_first_opening_at_its_moments() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let var = |name: &str| std::env::var(name).ok();
    let folder = PathBuf::from(var("COSMOS_PICTURES").expect("a folder"));
    std::fs::create_dir_all(&folder).unwrap();
    let many = var("COSMOS_PARTICLES").map_or(1_000_000, |n| n.parse().unwrap());
    let size = var("COSMOS_SIZE").map_or((1080, 1920), |s| {
        let (w, h) = s.split_once('x').expect("as 1080x1920");
        (w.parse().unwrap(), h.parse().unwrap())
    });
    let at = var("COSMOS_AT").unwrap_or("1.6,2.0,2.3,2.6,3.2,5.0".into());
    let at: Vec<f64> = at.split(',').map(|t| t.parse().unwrap()).collect();
    let frames = |t: f64| (t * 60.0).round() as usize;
    let more: usize = var("COSMOS_STEPS").map_or(0, |n| n.parse().unwrap());
    println!("{}, {many} particles, {size:?}", ctx.adapter_summary());
    let mut set = Set {
        ctx,
        renderer: Renderer::new(&ctx.device, &ctx.queue, FORMAT),
        target: patch_draw::make_texture(&ctx.device, "picture", size, 1, FORMAT),
        size,
        clock: Clock::new(ctx, many, crate::SEED, None, None, 0).unwrap(),
        display: Display::default(),
        camera: Camera::new(),
    };
    set.clock.slow.on = false;
    assert!(set.clock.want_solid(ctx, true), "{:?}", set.clock.error);
    OPENINGS[0].begin(ctx, &mut set.clock);
    // The run of a film is about a second old when it begins (`main::WARM_UP`).
    let ahead: f64 = var("COSMOS_AHEAD").map_or(1.0, |t| t.parse().unwrap());
    set.play(ahead);
    set.clock.paused = false;
    let mut guide = Guide::new(&OPENINGS[0], &set.clock);
    let end = at.iter().map(|t| frames(*t)).max().unwrap_or(0) + more;
    for k in 0..=end {
        guide.tick(1.0 / 60.0, &mut set.clock, &mut set.camera);
        let budget = set.clock.plan(1.0 / 60.0);
        set.clock.step(budget);
        assert!(set.clock.error.is_none(), "{:?}", set.clock.error);
        let _ = cubecl::future::block_on(ctx.client.sync());
        let Some(t) = at.iter().find(|t| (0..=more).any(|m| frames(**t) + m == k)) else {
            continue;
        };
        let after = k - frames(*t);
        if k == frames(at[0]) {
            // The moons' maps come over some pictures, from another thread.
            for _ in 0..150 {
                set.draw(None);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        let name = match after {
            0 => format!("at-{t:.2}"),
            n => format!("at-{t:.2}-{n:02}"),
        };
        set.draw(Some(&folder.join(format!("{name}.png"))));
        // Eye, field of view, the view's own rows, and each moon: place and radius.
        let tau = set.clock.tau();
        let frame = ring_frame(&set.camera, &set.display, set.clock.n, size, 1.0, tau);
        let sun = set.renderer.sun();
        let mut all = format!("eye {}\nsun {sun}\nview", set.camera.eye());
        for v in frame.view_proj.to_cols_array() {
            all += &format!(" {v}");
        }
        for o in set.own(tau) {
            all += &format!(
                "\nmoon {} {} {} {} {}",
                o.id, o.at.x, o.at.y, o.at.z, o.radius
            );
        }
        for i in set
            .clock
            .sim()
            .shown_impacts(tau)
            .iter()
            .flat_map(|m| &m.impacts)
        {
            let rest = (tau / set.clock.dt()).fract() * set.clock.dt();
            let age = i.age(set.clock.dt(), rest);
            all += &format!(
                "\nhit {} age {age} speed {} graze {}",
                i.id,
                i.speed.norm(),
                i.graze()
            );
        }
        std::fs::write(
            folder.join(format!("{name}.txt")),
            all.replace(['[', ']', ','], ""),
        )
        .unwrap();
        if var("COSMOS_BARE").is_some() {
            let sim = set.clock.sim();
            let light = light_view(&set.camera, &set.display, size, tau, false);
            let (handle, end) = match (sim.sprites(&ctx.client, tau), sim.image(&ctx.client, light))
            {
                (Some(s), _) => (s.pos, "pos"),
                (None, Some(image)) => (image, "u32"),
                (None, None) => (sim.out_pos.clone(), "pos"),
            };
            let bytes = ctx.client.read_one(handle).unwrap();
            std::fs::write(folder.join(format!("{name}.{end}")), &bytes[..]).unwrap();
        }
        if var("COSMOS_TIMES").is_some() {
            let mut all: Vec<f64> = (0..200)
                .map(|k| {
                    set.camera.now.distance *= if k % 2 == 0 { 1.000_01 } else { 0.999_99 };
                    let begun = Instant::now();
                    set.draw(None);
                    let idle = ctx.device.poll(wgpu::PollType::wait_indefinitely());
                    idle.expect("poll");
                    begun.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            all.sort_by(f64::total_cmp);
            let pass = set.renderer.gpu_render_ms.unwrap_or(0.0);
            println!(
                "{name:<14} median {:>6.2} ms, 95% {:>6.2}; scene and tone {pass:.2}",
                all[100], all[190]
            );
        } else {
            println!("{name}");
        }
    }
}
