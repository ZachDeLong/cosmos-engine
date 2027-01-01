//! How the ring is lit, in pictures without a window: the same places before and after a
//! change (research/notes/ring-light.md), and what they cost.
//!
//! ```text
//! COSMOS_PICTURES=FOLDER COSMOS_PARTICLES=50000000 COSMOS_SIZE=2560x1440 \
//!   cargo test --release -p cosmos-viewer pictures_of_the_light -- --ignored --nocapture
//! ```
//!
//! `COSMOS_VIEWS=a,b` takes only some of them, and with `COSMOS_TIMES=1` each is drawn over
//! and over while the ring stands still.
//! With `COSMOS_SHIMMER=1` there are eight more pictures of each, the camera turned a quarter
//! of a pixel farther in each, and with `COSMOS_BARE=1` the particles' counters beside each.

use super::*;
use crate::camera::{Camera, Pose, Roll};
use crate::door::{Door, Knock, Sign, Window};
use crate::hud::Display;
use crate::saturn::{self, Frame};
use crate::sim::{Clock, MoonChange};

struct Set {
    ctx: &'static GpuContext,
    egui: egui::Context,
    renderer: Renderer,
    painter: egui_wgpu::Renderer,
    target: wgpu::Texture,
    size: (u32, u32),
    belt: BeltMode,
    door: Door,
    clock: Clock,
    display: Display,
    camera: Camera,
}

impl Set {
    fn new(ctx: &'static GpuContext, particles: usize, size: (u32, u32)) -> Self {
        let mut renderer = Renderer::new(&ctx.device, &ctx.queue, FORMAT);
        (renderer.bodies, renderer.theme) = (false, Theme::Belt);
        let egui = egui::Context::default();
        crate::hud::style(&egui);
        let target = ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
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
        let mut door = Door::default();
        door.ask_for(particles);
        let mut belt = open(ctx, few(20_000));
        belt.show_hud = false;
        Self {
            ctx,
            egui,
            renderer,
            painter: egui_wgpu::Renderer::new(&ctx.device, FORMAT, Default::default()),
            target,
            size,
            belt,
            door,
            clock: Clock::new(ctx, 4096, 7, None, None, 0).unwrap(),
            display: Display::default(),
            camera: Camera::new(),
        }
    }

    fn with<R>(&mut self, does: impl FnOnce(&mut Door, &mut Window) -> R) -> R {
        let mut window = Window {
            ctx: self.ctx,
            belt: &mut self.belt,
            clock: &mut self.clock,
            display: &mut self.display,
            camera: &mut self.camera,
            opening: &mut None,
            renderer: &mut self.renderer,
            size: self.size,
        };
        does(&mut self.door, &mut window)
    }

    /// The next frame starts when the last one is done, as in the window.
    fn done(&self, index: wgpu::SubmissionIndex) {
        let wait = wgpu::PollType::Wait {
            submission_index: Some(index),
            timeout: None,
        };
        self.ctx.device.poll(wait).expect("poll");
    }

    /// A frame outside the ring, on the way to it.
    fn outside(&mut self, dt: f64) {
        let ctx = self.ctx;
        let view = self.target.create_view(&Default::default());
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        self.belt.step_frame(ctx, dt, self.size);
        ctx.client.flush().expect("flush compute");
        let nowhere = egui::Rect::from_min_size(egui::pos2(-9.0, -9.0), egui::vec2(1.0, 1.0));
        let raw = egui::RawInput {
            screen_rect: Some(nowhere),
            ..Default::default()
        };
        let mut with = Brushes {
            ctx,
            egui: &self.egui,
            renderer: &mut self.renderer,
            painter: &mut self.painter,
            format: FORMAT,
        };
        let belt = &mut self.belt;
        let painted = belt.paint(&mut with, &mut enc, &view, self.size, raw, 144.0);
        self.done(ctx.queue.submit([enc.finish()]));
        self.renderer.after_submit();
        self.belt.suns.after_submit();
        for id in &painted.free {
            self.painter.free_texture(id);
        }
    }

    /// A frame of `dt` seconds, as a picture if `save` is a file.
    fn frame(&mut self, dt: f64, save: Option<&Path>) {
        if !self.door.is_inside() {
            if !self.with(|door, w| door.tend(w)) {
                return self.outside(dt);
            }
        } else if !self.with(|door, w| door.turn(w, dt)) {
            return self.outside(dt);
        }
        let ctx = self.ctx;
        self.clock.slow.on = false;
        if self.clock.spray_begins() {
            self.clock.want_spray(ctx, true);
        }
        let budget = self.clock.plan(dt);
        self.clock.step(budget);
        assert!(self.clock.error.is_none(), "{:?}", self.clock.error);
        let tau = self.clock.tau();
        self.with(|door, w| door.lead(w, dt, tau));
        let view = self.target.create_view(&Default::default());
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let mut window = Window {
            ctx,
            belt: &mut self.belt,
            clock: &mut self.clock,
            display: &mut self.display,
            camera: &mut self.camera,
            opening: &mut None,
            renderer: &mut self.renderer,
            size: self.size,
        };
        let shared = self.door.draw(&mut window, &mut enc, &view, tau, None);
        let picture = save.map(|_| bench::encode_capture(&ctx.device, &mut enc, &self.target));
        self.done(ctx.queue.submit([enc.finish()]));
        self.renderer.after_submit();
        self.belt.painted_saturn(None);
        drop(shared);
        if let Some((path, picture)) = save.zip(picture) {
            bench::save_capture(&ctx.device, picture, path, FORMAT);
        }
    }

    /// Into the ring at Saturn.
    fn enter(&mut self) {
        self.frame(0.016, None);
        let saturn = self.belt.things.iter().find(|t| t.name == "Saturn");
        let who = saturn.expect("there").who;
        self.belt.flight.fly(who, &self.belt.things);
        let begun = Instant::now();
        while self.belt.flies() || !matches!(self.belt.door, Sign::Open { .. }) {
            self.frame(1.0 / 60.0, None);
            if let Sign::Shut { why, .. } = &self.belt.door {
                panic!("{why}");
            }
            assert!(begun.elapsed().as_secs() < 300, "{:?}", self.belt.door);
        }
        self.belt.knocks = Some(Knock::Enter);
        for _ in 0..70 {
            self.frame(1.0 / 60.0, None);
        }
        assert!(self.door.is_inside(), "{:?}", self.belt.door);
    }

    /// Towards the Sun, along the ring's own axes.
    fn sun(&self) -> DVec3 {
        let frame = self.belt.saturn().and_then(Frame::of).expect("Saturn");
        DVec3::from(frame.axes.map(|a| a.dot(-frame.r))).normalize()
    }

    /// The Sun over the x axis, and up on its side of the ring.
    fn axes(&self) -> [DVec3; 3] {
        let sun = self.sun();
        let x = DVec3::new(sun.x, sun.y, 0.0).normalize();
        let z = DVec3::Z * sun.z.signum();
        [x, z.cross(x), z]
    }

    /// `out` and `high` in 1000 km, `round` degrees from the Sun.
    fn place(&self, out: f64, high: f64, round: f64) -> DVec3 {
        let km = 1000.0 / cosmos_core::saturn::KM;
        let ([x, y, z], (s, c)) = (self.axes(), round.to_radians().sin_cos());
        (x * c + y * s) * (out * km) + z * (high * km)
    }

    fn stand(&mut self, eye: DVec3, to: DVec3) {
        let back = (eye - to).normalize();
        let pose = Pose {
            target: to.as_vec3(),
            yaw: back.y.atan2(back.x) as f32,
            pitch: back.z.asin() as f32,
            distance: (eye - to).length() as f32,
        };
        (self.camera.now, self.camera.goal) = (pose, pose);
        // Up is on the side in the Sun.
        let over = self.sun().z < 0.0;
        self.camera.roll = Roll::of(if over { std::f64::consts::PI } else { 0.0 });
    }

    fn moon(&self) -> DVec3 {
        let moons = self.clock.sim().shown_moons(self.clock.tau());
        let m = moons.first().expect("a moon").r;
        DVec3::new(m.x, m.y, m.z)
    }
}

/// The views, by name: where the eye is, what it looks at, and the panel's exposure.
fn views(set: &Set, hit: bool) -> Vec<(&'static str, DVec3, DVec3, f32)> {
    let far = |up: f64, round: f64, distance: f64| {
        let ([x, y, z], (s, c)) = (set.axes(), round.to_radians().sin_cos());
        let (sp, cp) = up.to_radians().sin_cos();
        ((x * c + y * s) * cp + z * sp) * distance
    };
    let o = DVec3::ZERO;
    if !hit {
        return vec![
            ("whole", far(22.0, 25.0, 4.2), o, 1.0),
            // As the ring that the game starts with is looked at (`ring_pictures.rs`).
            ("first-far", far(38.0, 40.0, 3.1), o, 1.0),
            (
                "first-start",
                far(9.0, 20.0, 2.9),
                far(0.0, 60.0, 0.93),
                1.0,
            ),
            (
                "first-low",
                set.place(150.0, 8.0, 25.0),
                set.place(113.0, 0.0, 45.0),
                1.0,
            ),
            ("first-against", far(14.0, 160.0, 2.8), o, 1.0),
            ("first-dark", far(-24.0, 60.0, 2.8), o, 1.0),
            ("whole-against", far(22.0, 155.0, 4.2), o, 1.0),
            ("whole-dark", far(-22.0, 155.0, 4.2), o, 1.0),
            (
                "low",
                set.place(124.0, 5.0, 20.0),
                set.place(119.0, 0.0, 40.0),
                1.0,
            ),
            (
                "low-against",
                set.place(124.0, 5.0, 150.0),
                set.place(119.0, 0.0, 130.0),
                1.0,
            ),
        ];
    }
    let moon = set.moon();
    // The film's shot `lane`, 4.4 seconds in.
    let eye = set.place(132.6, 6.2, 121.0);
    let to = set.place(114.2, 1.0, 90.0).lerp(moon, 0.8);
    let x = set.axes()[0];
    let away = eye - moon;
    let mirrored = moon + away - x * (2.0 * away.dot(x));
    let usual = saturn::usual(set.sun().as_vec3());
    let (yaw, pitch) = (usual.yaw as f64, usual.pitch as f64);
    let back = DVec3::new(
        pitch.cos() * yaw.cos(),
        pitch.cos() * yaw.sin(),
        pitch.sin(),
    );
    let z = set.axes()[2];
    let near = (away.normalize() + z * 0.5).normalize() * 0.16;
    vec![
        ("lane", eye, to, 1.78),
        ("lane-behind", mirrored, moon.lerp(to, 0.2), 1.0),
        ("usual", back * usual.distance as f64, o, 1.0),
        ("hand", moon + back * 0.55, moon, 1.0),
        ("spray", moon + near, moon, 1.0),
    ]
}

/// The ring untouched and as a moon goes through it, from fixed places.
#[test]
#[ignore = "to look at"]
fn pictures_of_the_light() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let var = |name: &str| std::env::var(name).ok();
    let folder = PathBuf::from(var("COSMOS_PICTURES").expect("a folder"));
    let many = var("COSMOS_PARTICLES").map_or(10_000_000, |n| n.parse().unwrap());
    let size = var("COSMOS_SIZE").map_or((2560, 1440), |s| {
        let (w, h) = s.split_once('x').expect("as 2560x1440");
        (w.parse().unwrap(), h.parse().unwrap())
    });
    let wanted = var("COSMOS_VIEWS");
    let wants = |name: &str| {
        let some = wanted.as_ref();
        some.is_none_or(|w| w.split(',').any(|w| w == name))
    };
    let times = var("COSMOS_TIMES").is_some();
    println!("{}, {many} particles, {size:?}", ctx.adapter_summary());
    let mut set = Set::new(ctx, many, size);
    set.enter();
    let usual = Display::default().exposure;
    let show = |set: &mut Set, hit: bool| {
        set.clock.paused = true;
        for (name, eye, to, light) in views(set, hit) {
            if !wants(name) {
                continue;
            }
            set.stand(eye, to);
            set.display.exposure = usual * light;
            // Maps for this place. And whoever comes to the other side of the ring's plane
            // from one frame to the next has mist before the eyes for more than a second.
            for _ in 0..120 {
                set.frame(1.0 / 60.0, None);
            }
            let path = folder.join(format!("{name}.png"));
            set.frame(1.0 / 60.0, Some(&path));
            if var("COSMOS_BARE").is_some() {
                let (tau, look) = (set.clock.tau(), &set.display);
                let light = crate::light_view(&set.camera, look, size, tau, true);
                let image = set.clock.sim().image(&ctx.client, light).unwrap();
                let bytes = ctx.client.read_one(image).unwrap();
                std::fs::write(folder.join(format!("{name}.u32")), &bytes[..]).unwrap();
            }
            if var("COSMOS_SHIMMER").is_some() {
                let pixel = 2.0 * (0.5 * crate::render::flight::FOV_Y).tan() / set.size.1 as f64;
                let across = (to - eye).cross(set.axes()[2]).normalize();
                for k in 1..=8 {
                    let by = across * ((to - eye).length() * pixel * 0.25 * k as f64);
                    set.stand(eye, to + by);
                    set.frame(1.0 / 60.0, None);
                    let path = folder.join(format!("{name}-{k}.png"));
                    set.frame(1.0 / 60.0, Some(&path));
                }
            }
            if times {
                let mut all: Vec<f64> = (0..200)
                    .map(|k| {
                        // Otherwise the counters of the last picture would do.
                        set.camera.now.distance *= if k % 2 == 0 { 1.000_01 } else { 0.999_99 };
                        let begun = Instant::now();
                        set.frame(1.0 / 60.0, None);
                        let idle = ctx.device.poll(wgpu::PollType::wait_indefinitely());
                        idle.expect("poll");
                        begun.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();
                all.sort_by(f64::total_cmp);
                let pass = set.renderer.gpu_render_ms.unwrap_or(0.0);
                println!(
                    "{name:<14} median {:>6.2} ms, 95% {:>6.2}, longest {:>6.2}; scene and tone {pass:.2}",
                    all[100], all[190], all[199]
                );
            } else {
                println!("{name}");
            }
        }
        set.clock.paused = false;
    };
    show(&mut set, false);
    // The moon of the film's shot `lane`, thrown at 170 degrees from the Sun.
    let at = set.place(0.94 * cosmos_core::saturn::KM / 1000.0, 0.0, 170.0);
    let push = -at.normalize() * (0.3 / 0.94f64.sqrt());
    assert!(set.clock.want_solid(ctx, true), "{:?}", set.clock.error);
    set.clock.pending_moons.push(MoonChange::Add {
        mass: 4e-5,
        pos: [at.x, at.y],
        push: [push.x, push.y],
    });
    for k in 0..264 {
        let t = k as f64 / 60.0;
        let slow = -1.6 + 0.18 * ((t - 1.4) / 1.2).clamp(0.0, 1.0) + 0.017 * (t - 2.6).max(0.0);
        set.clock.speed = 10f64.powf(slow);
        set.frame(1.0 / 60.0, None);
    }
    show(&mut set, true);
}
