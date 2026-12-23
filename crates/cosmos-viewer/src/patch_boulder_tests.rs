//! Tests of the boulder as the player has it, and pictures of it without a
//! window.

use super::*;
use crate::render::Renderer;
use std::path::PathBuf;

/// The boulder flies as the hand went, up to the limit, and not at all from
/// a hand that holds still.
#[test]
fn a_throw_is_as_fast_as_the_hand() {
    let v = throw(DVec2::new(0.0, 75.4), 20.0);
    assert!(v[0] == 0.0 && (v[1] - 100.0).abs() < 0.1 && v[2] == 0.0);
    assert_eq!(throw(DVec2::new(10.0, -10.0), 20.0), [0.0; 3]);
    for a in 0..12 {
        let (s, c) = (0.5 * f64::from(a)).sin_cos();
        let v = throw(DVec2::new(c, s) * 5000.0, 20.0);
        let far = v[0].hypot(2.0 * v[1]);
        assert!((far - LOOP).abs() < 1e-9 && (v[0] * s - v[1] * c).abs() < 1e-9);
    }
}

/// Slow for three seconds, then faster without a jump.
#[test]
fn the_first_hit_is_slow() {
    let at = |t: f64| slowed(t, 60.0, 240.0);
    assert_eq!(at(0.0), 0.25);
    assert_eq!((at(2.9), at(4.0), at(100.0)), (at(0.0), 1.0, 1.0));
    let all: Vec<f64> = (0..=60).map(|k| at(3.0 + f64::from(k) / 60.0)).collect();
    assert!(all.windows(2).all(|w| w[1] > w[0] && w[1] < 1.03 * w[0]));
    // A slow boulder, or time that is slow already, needs nothing.
    assert_eq!(slowed(0.0, 60.0, 40.0), 1.0);
    assert_eq!(slowed(0.0, 60.0, 0.0), 1.0);
}

/// At most one step a frame, and no move longer than allowed.
#[test]
fn steps_are_short_enough() {
    let dt = std::f64::consts::TAU / f64::from(STEPS);
    for rate in [0.005, 0.1, 0.27, 0.5, 0.9, 1.0, 2.0] {
        for speed in [0.0, 80.0, 100.0, 200.0, 300.0, 600.0] {
            let m = divided(rate, dt, speed);
            let far = speed * dt / f64::from(m.shorter * m.each);
            assert!(far < 1.27, "{far} at {rate}, {speed}");
            assert!(rate.min(1.0) * f64::from(m.shorter) <= 1.0 + 1e-6);
        }
    }
    assert_eq!(
        divided(0.265, dt, 300.0),
        Moves {
            shorter: 2,
            each: 2
        }
    );
    let each = [100.0, 200.0, 300.0].map(|v| divided(1.0, dt, v).each);
    assert_eq!(each, [1, 2, 3]);
}

/// The image nearest to a place, in a patch that slides.
#[test]
fn the_nearest_copy() {
    let p = DVec2::new(40.0, -45.0);
    assert_eq!(image_near(p, DVec2::ZERO, 100.0, 30.0), p);
    let out = image_near(p, DVec2::new(130.0, -70.0), 100.0, 30.0);
    assert_eq!(out, DVec2::new(140.0, -75.0));
    let up = image_near(p, DVec2::new(20.0, 190.0), 100.0, 30.0);
    assert_eq!(up, DVec2::new(40.0, 155.0));
}

/// A patch in the mode as the window has it, and its frames without one.
struct Desk {
    p: PatchMode,
    gpu: &'static GpuContext,
}

impl Desk {
    const SIZE: (f32, f32) = (1920.0, 1080.0);
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    fn new(gpu: &'static GpuContext, particles: usize) -> Self {
        let mut plan = Plan::default();
        plan.choice.particles = particles;
        Self::with(gpu, &plan)
    }

    fn with(gpu: &'static GpuContext, plan: &Plan) -> Self {
        let mut p = PatchMode::new(gpu, Self::FORMAT, plan).expect("a patch");
        // The view starts a little off the middle.
        p.camera.goal.target = glam::Vec3::new(0.3, -0.2, 0.0);
        p.camera.now = p.camera.goal;
        let mut desk = Self { p, gpu };
        desk.frames(5);
        desk
    }

    fn frame(&mut self) {
        let (p, gpu) = (&mut self.p, self.gpu);
        p.camera.update(1.0 / 60.0);
        p.boulder_wishes(gpu);
        p.advance(gpu, 1.0 / 60.0);
        let ahead = p.part * p.patch.stride() * p.patch.dt();
        p.patch.show_boulder(p.boulder_in_hand());
        let shown = p.patch.shown(&gpu.client, ahead);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        p.look_at_boulder(gpu, &mut enc, &shown);
        gpu.queue.submit([enc.finish()]);
        p.boulder_submitted();
        let done = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
    }

    fn frames(&mut self, n: usize) {
        (0..n).for_each(|_| self.frame());
    }

    /// The pixel that shows a place in the plane.
    fn pixel(&self, at: DVec2) -> (f64, f64) {
        let (vp, ..) = self.p.camera.matrices(Self::SIZE.0 / Self::SIZE.1);
        let p = (at / f64::from(UNIT)).as_vec2();
        let px = project(vp, p.x, p.y, Self::SIZE, 1.0).expect("in view");
        (f64::from(px.x), f64::from(px.y))
    }

    /// Grab the boulder at `from`, and let go of it at `to` after a tenth of
    /// a second.
    fn fling(&mut self, from: DVec2, to: DVec2, wait: f64) {
        let (gpu, size) = (self.gpu, Self::SIZE);
        assert!(self.p.grab(gpu, self.pixel(from), size, 1.0), "missed");
        for k in 1..=10 {
            let part = f64::from(k) / 10.0;
            let px = self.pixel(from.lerp(to, part));
            self.p.carry(px, size, 1.0 + 0.1 * part);
        }
        self.p.open_hand(gpu, 1.1 + wait);
    }

    fn loose(&self) -> &Loose {
        match &self.p.boulder.is {
            Is::Loose(l) => l,
            _ => panic!("not in the ring"),
        }
    }

    fn bits(&self) -> Vec<u32> {
        let all = self.p.patch.bodies(&self.gpu.client);
        let each = all.pos.iter().chain(&all.vel).flatten();
        each.map(|q| q.to_bits()).collect()
    }
}

/// From B to the throw: time stands still, the boulder flies as the hand
/// went, slowly at first, and the view goes along. Then the same throw again
/// gives the same.
#[test]
fn put_grabbed_flung_and_thrown_again() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut d = Desk::new(gpu, 6_000);
    let middle = d.p.looks_at();
    d.p.key(&Key::Character("b".into()));
    d.frame();
    assert!(d.p.boulder.holds_time());
    let (time, still) = (d.p.time(), d.bits());
    d.frames(5);
    assert!(d.p.time() == time && d.bits() == still, "time went on");
    let b = d.p.boulder_in_hand().expect("in hand");
    assert!(
        DVec2::new(b.pos[0], b.pos[1]).distance(middle) < 1.0,
        "{b:?}"
    );

    // Beside it there is nothing to grab.
    let beside = d.pixel(middle + DVec2::new(0.0, 60.0));
    assert!(!d.p.grab(gpu, beside, Desk::SIZE, 0.0));
    // 15 radii in a tenth of a second: 150 a second, a speed of 199.
    d.fling(middle, middle + DVec2::new(15.0, 0.0), 0.0);
    let l = d.loose();
    assert!((l.seen.vel[0] - 150.0 / SHOWN).abs() < 3.0, "{:?}", l.seen);
    assert!(l.seen.vel[1].abs() < 2.0 && !d.p.paused);

    // For a second it crosses 60 radii a second, and the view goes along.
    d.frames(60);
    let slow = (d.p.time() - time) * RATE / 60.0;
    let l = d.loose();
    assert!((l.slow - 60.0).abs() < 1e-3);
    assert!((l.slowed - 60.0 / (l.seen.speed() * SHOWN)).abs() < 0.02);
    assert!(l.since > 0.95 && slow < 0.5, "{slow}");
    let now = d.p.boulder.place(d.p.time()).expect("loose");
    let real = d.p.patch.boulder(&gpu.client).expect("in the ring");
    let ahead = d.p.part * d.p.patch.stride() * d.p.patch.dt();
    let real = real.after(ahead);
    let off = |a: &Boulder, b: &Boulder| (a.pos[0] - b.pos[0]).hypot(a.pos[1] - b.pos[1]);
    assert!(off(&now, &real) < 0.05, "{now:?} is really {real:?}");
    let from = middle + DVec2::new(15.0, 0.0);
    let (size, shift) = (d.p.patch.setup().size, d.p.slide_now());
    let flat = DVec2::new(now.pos[0], now.pos[1]);
    let gone = image_near(flat, from + DVec2::X * 60.0, size, shift).x - from.x;
    assert!((40.0..65.0).contains(&gone), "{gone}");
    let at = d.p.looks_at();
    assert!(image_near(at, flat, size, shift).distance(flat) < 0.01);
    // Then time runs as before, and the view has risen.
    d.frames(200);
    assert_eq!(d.loose().slowed, 1.0);
    let goal = d.p.camera.goal;
    assert!((goal.pitch - HIGH).abs() < 1e-4 && (goal.distance - 3.6).abs() < 1e-3);

    let first = d.bits();
    d.p.boulder.repeat = true;
    d.frame();
    assert!(d.p.boulder.holds_time() && d.p.time() == time);
    assert!(d.bits() == still, "not as before the throw");
    let goal = d.p.camera.goal;
    assert_eq!((goal.pitch, goal.distance), (HOME.pitch, HOME.distance));
    let b = d.p.boulder_in_hand().expect("in hand");
    assert!(DVec2::new(b.pos[0], b.pos[1]).distance(from) < 0.5);
    d.fling(from, from + DVec2::new(15.0, 0.0), 0.0);
    d.frames(100);
    assert!(d.bits() != first && d.p.camera.goal.pitch > HOME.pitch + 0.05);
    // The player's own turn of the view stays.
    d.p.keep_view();
    d.p.camera.goal.pitch = 0.3;
    d.frames(200);
    assert_eq!(d.p.camera.goal.pitch, 0.3);

    // Out of the ring, and the ring goes on.
    d.p.boulder.take = true;
    d.frames(3);
    assert!(!d.p.patch.has_boulder() && matches!(d.p.boulder.is, Is::Away));
    assert!(d.p.patch.moves() == Moves::default());
}

/// The mouse as the window reports it: B, grab, fling and let go. Beside the
/// boulder the left button turns the view, which still goes along. The right one
/// moves it, and it stays behind.
#[test]
fn the_mouse_throws_it() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut d = Desk::new(gpu, 6_000);
    let device_id = winit::event::DeviceId::dummy();
    let moved = |(x, y): (f64, f64)| WindowEvent::CursorMoved {
        device_id,
        position: (x, y).into(),
    };
    let press = |state, button| WindowEvent::MouseInput {
        device_id,
        state,
        button,
    };
    let (down, up) = (ElementState::Pressed, ElementState::Released);
    let (left, right) = (MouseButton::Left, MouseButton::Right);
    let (mut mouse, mut buttons) = ((0.0, 0.0), (false, false));
    let mut send = |d: &mut Desk, event: WindowEvent, now: f64| {
        let pointer = (&mut mouse, &mut buttons);
        d.p.pointer(gpu, &event, pointer, false, Desk::SIZE, now);
    };
    d.p.key(&Key::Character("b".into()));
    d.frame();
    let from = d.p.looks_at();
    let a = d.pixel(from);
    send(&mut d, moved(a), 1.0);
    send(&mut d, press(down, left), 1.0);
    assert!(d.p.has_grip());
    // Up on the screen, 25 radii in a tenth of a second.
    let way = DVec2::new(-0.87, -0.5) * 25.0;
    for k in 1..=12 {
        let part = f64::from(k) / 12.0;
        let to = moved(d.pixel(from + way * part));
        send(&mut d, to, 1.0 + 0.1 * part);
    }
    d.frame();
    send(&mut d, press(up, left), 1.1);
    let l = d.loose();
    let [u, v, _] = l.seen.vel;
    assert!((u.hypot(2.0 * v) - LOOP).abs() < 1.0 && (v / u - 0.5 / 0.87).abs() < 0.02);
    let landed = DVec2::new(l.seen.pos[0], l.seen.pos[1]);
    assert!(landed.distance(from + way) < 0.5);
    d.frames(30);

    // Far from the boulder, on empty space.
    let yaw = d.p.camera.goal.yaw;
    send(&mut d, moved((300.0, 900.0)), 2.0);
    send(&mut d, press(down, left), 2.0);
    send(&mut d, moved((340.0, 900.0)), 2.1);
    send(&mut d, press(up, left), 2.1);
    assert!(d.p.camera.goal.yaw != yaw && d.p.boulder.follows);
    assert!(d.p.boulder.from.is_none(), "the view would still rise");
    send(&mut d, press(down, right), 2.2);
    send(&mut d, moved((300.0, 880.0)), 2.3);
    send(&mut d, press(up, right), 2.3);
    assert!(!d.p.boulder.follows);

    // Grabbed in flight, time stops. The window loses the mouse: it stays.
    let now = d.p.boulder.place(d.p.time()).expect("loose");
    let at = image_near(
        DVec2::new(now.pos[0], now.pos[1]),
        d.p.looks_at(),
        d.p.patch.setup().size,
        d.p.slide_now(),
    );
    d.p.camera.now = d.p.camera.goal;
    let px = d.pixel(at);
    send(&mut d, moved(px), 3.0);
    send(&mut d, press(down, left), 3.0);
    assert!(d.p.has_grip() && d.p.boulder.holds_time());
    send(&mut d, WindowEvent::Focused(false), 3.1);
    assert!(!d.p.has_grip() && d.p.boulder.holds_time());
}

/// A hand that has stopped puts it down. Taken up again and put away with
/// Escape, it is where it was.
#[test]
fn put_down_and_taken_up_again() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut d = Desk::new(gpu, 6_000);
    d.p.boulder.radius = 12.0;
    d.p.boulder.bring = true;
    d.frame();
    // Esc before it was in the ring: it is gone.
    d.p.key(&Key::Named(NamedKey::Escape));
    d.frame();
    assert!(matches!(d.p.boulder.is, Is::Away) && !d.p.stop);
    d.p.boulder.bring = true;
    d.frame();
    let middle = d.p.looks_at();
    d.fling(middle, middle + DVec2::new(-8.0, 5.0), 0.2);
    assert_eq!(d.loose().seen.vel, [0.0; 3]);
    assert!(!d.p.boulder.follows);
    d.frames(30);
    // Without a boulder as fast as that, time runs as chosen.
    assert_eq!(d.loose().slowed, 1.0);

    let real = d.p.patch.boulder(&gpu.client).expect("in the ring");
    assert_eq!(real.radius, 12.0);
    let at = DVec2::new(real.pos[0], real.pos[1]);
    assert!(d.p.grab(gpu, d.pixel(at), Desk::SIZE, 5.0));
    assert!(d.p.boulder.holds_time() && !d.p.patch.has_boulder());
    let before = d.bits();
    d.p.carry(d.pixel(at + DVec2::new(20.0, 0.0)), Desk::SIZE, 5.1);
    d.p.boulder.cancel = true;
    d.frame();
    let back = d.p.patch.boulder(&gpu.client).expect("back in the ring");
    let off = (back.pos[0] - real.pos[0]).hypot(back.pos[1] - real.pos[1]);
    assert!(off < 1.0 && d.p.patch.has_boulder(), "{real:?}, {back:?}");
    assert!(before.len() == d.bits().len());

    // Another patch has none.
    let mut loader = Loader::default();
    d.p.restart = true;
    for _ in 0..2000 {
        d.p.follow_choice(gpu, &mut loader);
        d.p.get_next_ready(gpu);
        d.frame();
        if matches!(d.p.boulder.is, Is::Away) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(matches!(d.p.boulder.is, Is::Away) && !d.p.patch.has_boulder());
    assert!(d.p.boulder.again.is_none());
}

/// When time runs slower than chosen, the panel says whether that is because of
/// the boulder. Where it would be slower anyway, it says that.
#[test]
fn the_panel_says_what_slows_time() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut d = Desk::new(gpu, 30_000);
    d.p.boulder.script = Some([20.0, 300.0, 180.0]);
    d.frame();
    d.p.patch.divide(Moves {
        shorter: 1,
        each: 3,
    });
    let ctx = egui::Context::default();
    crate::hud::style(&ctx);
    let says = |d: &mut Desk, step_ms: f64, what: &str| {
        d.p.pace = Pace::new(&OnCard(&mut d.p.patch, &gpu.client), step_ms, 4.0);
        d.p.reached = 0.8;
        let mut show = || {
            super::super::tests::texts(&ctx, vec![], |ui| {
                d.p.ui(ui.ctx(), 60.0, None);
            })
        };
        show();
        show().iter().any(|t| t.0.starts_with(what))
    };
    // Between what one move and three moves a step may take.
    let sum = |c: Vec<f64>| c.iter().sum::<f64>();
    let more = sum(d.p.patch.costs_with(3)) / sum(d.p.patch.costs_with(1));
    let room = (1..200).map(|k| 0.1 * f64::from(k));
    let room = room.take_while(|ms| d.p.pace.keeps_up(ms + 4.0 - d.p.pace.draw_ms()));
    let step = room.last().expect("some") * 0.5 * (1.0 + more);
    let (its, all) = ("A boulder this fast", "This is too much");
    assert!(says(&mut d, step, its) && !says(&mut d, step, all));
    assert!(says(&mut d, 2.0 * step, all) && !says(&mut d, 2.0 * step, its));
}

/// Draws what the window would show.
struct Studio {
    egui: egui::Context,
    words: egui_wgpu::Renderer,
    backdrop: Renderer,
    folder: PathBuf,
    frames: u32,
}

impl Studio {
    fn new(gpu: &GpuContext) -> Self {
        let egui = egui::Context::default();
        crate::hud::style(&egui);
        let folder = std::env::var_os("COSMOS_PICTURES").expect("COSMOS_PICTURES");
        Self {
            egui,
            words: egui_wgpu::Renderer::new(&gpu.device, Desk::FORMAT, Default::default()),
            backdrop: Renderer::new(&gpu.device, &gpu.queue, Desk::FORMAT),
            folder: folder.into(),
            frames: 0,
        }
    }

    fn picture(&mut self, d: &mut Desk, name: &str) {
        let (p, gpu) = (&mut d.p, d.gpu);
        let size = Desk::SIZE;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1));
        let mut panels = || {
            self.frames += 1;
            let raw = egui::RawInput {
                screen_rect: Some(rect),
                time: Some(f64::from(self.frames) / 60.0),
                ..Default::default()
            };
            self.egui.run_ui(raw, |ui| _ = p.ui(ui.ctx(), 60.0, None))
        };
        // Panels fade in.
        let mut out = panels();
        for _ in 0..30 {
            let new = panels();
            let mut all = std::mem::take(&mut out.textures_delta.set);
            for (id, new) in new.textures_delta.set.clone() {
                all.entry(id).or_default().extend(new);
            }
            out = new;
            out.textures_delta.set = all;
        }
        let ahead = p.part * p.patch.stride() * p.patch.dt();
        p.patch.show_boulder(p.boulder_in_hand());
        let shown = p.patch.shown(&gpu.client, ahead);
        let px = (size.0 as u32, size.1 as u32);
        let to = crate::patch_draw::make_texture(&gpu.device, "picture", px, 1, Desk::FORMAT);
        let view = to.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let scene = p.scene(&shown, &p.camera);
        let mut time = GpuTime::new(&gpu.device, &gpu.queue);
        let back = &mut self.backdrop;
        (p.draw).encode(gpu, back, &mut enc, &view, px, &scene, &mut time);
        crate::clip::paint(
            &self.egui,
            &mut self.words,
            out,
            (&gpu.device, &gpu.queue, &mut enc),
            (&view, px),
            wgpu::LoadOp::Load,
        );
        let shot = crate::bench::encode_capture(&gpu.device, &mut enc, &to);
        gpu.queue.submit([enc.finish()]);
        let file = self.folder.join(format!("{name}.png"));
        crate::bench::save_capture(&gpu.device, shot, &file, Desk::FORMAT);
    }
}

fn numbers(name: &str) -> Vec<f64> {
    let text = std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let each = text.split([',', ' ']).filter(|x| !x.is_empty());
    each.map(|x| x.parse().expect("a number")).collect()
}

/// The settings in `COSMOS_SET`.
fn plan() -> Plan {
    let mut plan = Plan::default();
    for set in std::env::var("COSMOS_SET")
        .iter()
        .flat_map(|s| s.split(' '))
    {
        plan.set(set).expect("a setting");
    }
    plan
}

/// What the player sees of a throw, without a window: `cargo test -p
/// cosmos-viewer --release film_of_a_throw -- --ignored`. `COSMOS_PICTURES` is
/// the folder, `COSMOS_THROW` is RADIUS,SPEED,DEGREES, `COSMOS_AT` are the
/// seconds after the throw, and `COSMOS_SET` has settings as for `--patch-set`.
/// With `COSMOS_BARE` set the panels are hidden.
#[test]
#[ignore = "writes pictures"]
fn film_of_a_throw() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut d = Desk::with(gpu, &plan());
    let mut studio = Studio::new(gpu);
    d.p.show_hud = std::env::var_os("COSMOS_BARE").is_none();
    let throw = numbers("COSMOS_THROW");
    d.p.boulder.script = Some([throw[0], throw[1], throw[2]]);
    let mut frames = 0;
    for at in numbers("COSMOS_AT") {
        let until = (60.0 * at).round() as usize;
        d.frames(until - frames);
        frames = until;
        studio.picture(&mut d, &format!("{at}"));
    }
}

/// What the player sees with the boulder in hand.
#[test]
#[ignore = "writes pictures"]
fn pictures_of_the_hand() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut plan = Plan::default();
    plan.set("warm=1500").expect("a setting");
    let mut d = Desk::with(gpu, &plan);
    let mut studio = Studio::new(gpu);
    studio.picture(&mut d, "before");
    d.p.boulder.bring = true;
    d.frame();
    studio.picture(&mut d, "waits");
    let from = d.p.looks_at();
    let now = crate::flick_time();
    assert!(d.p.grab(gpu, d.pixel(from), Desk::SIZE, now - 0.1));
    for k in 1..=10 {
        let part = f64::from(k) / 10.0;
        let to = from + DVec2::new(-9.0, 9.0) * part;
        d.p.carry(d.pixel(to), Desk::SIZE, now - 0.1 + 0.1 * part);
    }
    studio.picture(&mut d, "moves");
    std::thread::sleep(Duration::from_millis(400));
    studio.picture(&mut d, "still");
}

/// How long the frames of a throw take, steps and picture as in the window but
/// without showing it: `cargo test -p cosmos-viewer --release frames_of_a_throw
/// -- --ignored --nocapture`, with `COSMOS_THROW` and `COSMOS_SET` as above. The
/// throw comes after 5 s, and those are left out.
#[test]
#[ignore = "a measurement"]
fn frames_of_a_throw() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut d = Desk::with(gpu, &plan());
    let mut backdrop = Renderer::new(&gpu.device, &gpu.queue, Desk::FORMAT);
    let px = (Desk::SIZE.0 as u32, Desk::SIZE.1 as u32);
    let to = crate::patch_draw::make_texture(&gpu.device, "frame", px, 1, Desk::FORMAT);
    let view = to.create_view(&Default::default());
    let throw = numbers("COSMOS_THROW");
    let encoder = || gpu.device.create_command_encoder(&Default::default());
    let (mut times, mut all) = (Vec::new(), Vec::new());
    for k in 0..1200 {
        let begun = Instant::now();
        let p = &mut d.p;
        if k == 300 {
            p.boulder.script = Some([throw[0], throw[1], throw[2]]);
        }
        let parts = p.gpu.take();
        p.learn(&parts);
        let mark = |p: &mut PatchMode, name| {
            let mut enc = encoder();
            p.gpu.mark(&mut enc, name);
            gpu.queue.submit([enc.finish()]);
        };
        p.camera.update(1.0 / 60.0);
        mark(p, STEPS_TAKEN);
        p.boulder_wishes(gpu);
        let before = p.time();
        p.advance(gpu, 1.0 / 60.0);
        gpu.client.flush().expect("flush");
        mark(p, GETTING_READY);
        p.to_start[0] = begun.elapsed().as_secs_f64() * 1e3;
        mark(p, WAITING);
        let passed = (p.time() - before) / p.patch.dt();
        let started = Instant::now();
        mark(p, SHOWING);
        let ahead = p.part * p.patch.stride() * p.patch.dt();
        p.patch.show_boulder(p.boulder_in_hand());
        let shown = p.patch.shown(&gpu.client, ahead);
        gpu.client.flush().expect("flush");
        mark(p, SCREEN);
        p.to_start[1] = started.elapsed().as_secs_f64() * 1e3;
        let mut enc = encoder();
        let scene = p.scene(&shown, &p.camera);
        (p.draw).encode(gpu, &mut backdrop, &mut enc, &view, px, &scene, &mut p.gpu);
        p.look_at_boulder(gpu, &mut enc, &shown);
        p.gpu.end(&mut enc);
        gpu.queue.submit([enc.finish()]);
        p.gpu.after_submit();
        p.boulder_submitted();
        let done = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        let ms = begun.elapsed().as_secs_f64() * 1e3;
        let speed = match &p.boulder.is {
            Is::Loose(l) => l.seen.speed(),
            _ => 0.0,
        };
        let on_card: f64 = parts.iter().map(|p| p.1).sum();
        let what = format!(
            "step {:.2}, draw {:.2}, to start {:.2?}, share {:.2}, {:?}, passed {passed:.2}",
            p.pace.step_ms(),
            p.pace.draw_ms(),
            p.to_start,
            p.fineness.share(),
            p.patch.next_piece()
        );
        all.push((parts, what));
        times.push((ms, passed, p.patch.moves(), speed, on_card, p.reached));
        // As the window does it with long steps.
        hold_until(begun + Duration::from_secs_f64(1.0 / 60.0));
    }
    let show = |name: &str, c: &[(f64, f64, Moves, f64, f64, f64)]| {
        let mut ms: Vec<f64> = c.iter().map(|t| t.0).collect();
        ms.sort_by(f64::total_cmp);
        let mut card: Vec<f64> = c.iter().map(|t| t.4).collect();
        card.sort_by(f64::total_cmp);
        let passed = c.iter().map(|t| t.1).sum::<f64>() / c.len() as f64;
        let mid = &c[c.len() / 2];
        let q = |f: f64| ms[((ms.len() - 1) as f64 * f) as usize];
        println!(
            "{name}: speed {:.0}, {:?}, median {:.2} ms, p95 {:.2}, longest {:.2}, on the card {:.2}, time runs at {passed:.2}, says {:.2}",
            mid.3,
            mid.2,
            q(0.5),
            q(0.95),
            q(1.0),
            card[card.len() / 2],
            mid.5
        );
    };
    println!("{:?}, {} particles", d.p.patch.gravity(), d.p.patch.len());
    for (k, (parts, what)) in all.iter().enumerate().filter(|(k, _)| k % 30 == 15) {
        let list: Vec<String> = (parts.iter())
            .map(|(name, ms)| format!("{name} {ms:.2}"))
            .collect();
        println!("frame {k}: {what}: {}", list.join(", "));
    }
    show("before", &times[60..300]);
    show("after the throw", &times[301..]);
    for (k, c) in times[300..].chunks(60).enumerate() {
        show(&format!("second {k}"), c);
    }
}
