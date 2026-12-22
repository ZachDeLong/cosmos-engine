//! The "Ring patch" mode: a small square of ring seen up close, where
//! particles bounce off each other and clump under their own gravity
//! (docs/RING-PATCH.md, section 5). Exploratory: no accuracy claim.
//!
//! The big ring stands still meanwhile. The simulation is
//! `cosmos_gpu::patch`, the drawing `patch_draw`. Between two steps every
//! particle is drawn where its own orbit takes it, so slow motion is smooth
//! and nothing passes through anything the simulation does not let through.

use crate::camera::{Camera, Pose};
use crate::gpu_time::GpuTime;
use crate::patch_draw::{PatchDraw, Scene, UNIT};
use crate::{Args, Gfx, RECORD_FROM, SETTLE, bench, record};
use cosmos_gpu::GpuContext;
use cosmos_gpu::patch::{Patch, Setup, scatter_start, side};
use egui::{Color32, RichText};
use std::time::{Duration, Instant};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

/// Steps per orbit, and per second of watching at speed 1: an orbit in 8.3 s.
const STEPS: u32 = 500;
const RATE: f64 = 60.0;
/// The parting speed of overlapping pairs per unit of overlap. Without it,
/// resting particles sink into each other (ring-patch-gravity.md).
const PUSH: f64 = 10.0;
/// The most particles that attract each other, all pairs being added up.
pub const MOST_WITH_GRAVITY: usize = 60_000;
/// The same with gravity on a mesh, a trial (docs/RING-PATCH-MESH.md).
const MOST_WITH_MESH: usize = 3_000_000;
const COUNTS: [usize; 8] = [
    5_000, 15_000, 30_000, 45_000, 60_000, 250_000, 1_000_000, 3_000_000,
];
/// GPU time that the steps of one frame may take, in ms, if more than one.
const STEP_BUDGET: f64 = 10.0;

/// With steps longer than this, in ms, frames are held to 60 a second. Without
/// that, frames with a step and quick ones without take turns, and motion looks
/// uneven although every position is right.
const LONG_STEP: f64 = 3.0;
const FRAME: Duration = Duration::from_micros(16_600);

type Range = std::ops::RangeInclusive<f64>;
const DENSITY: Range = 0.1..=2.0;
const BOUNCE: Range = 0.1..=0.6;
const HILL: Range = 0.5..=0.9;
const SPEED: Range = 0.005..=4.0;

const ACCENT: Color32 = Color32::from_rgb(150, 178, 214);
const DIM: Color32 = Color32::from_rgb(120, 126, 138);
const WARN: Color32 = Color32::from_rgb(230, 170, 90);
const BAD: Color32 = Color32::from_rgb(235, 100, 90);
const MARGIN: f32 = 14.0;
const HONEST: &str = "Exploratory: no accuracy claim. The patch repeats at its edges.";
const TRIAL: &str = "Trial: gravity on a mesh";

/// What the player sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub particles: usize,
    /// Optical depth: all particles' cross-sections over the patch's area.
    pub density: f64,
    pub bounce: f64,
    /// Hill radius of a touching pair over the sum of its radii. It grows with
    /// the distance from the planet.
    pub hill: f64,
    pub gravity: bool,
    /// Gravity on a mesh instead of between all pairs: a trial that only
    /// `--patch-set gravity=mesh` turns on.
    pub mesh: bool,
    pub speed: f64,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            particles: MOST_WITH_GRAVITY,
            density: 0.5,
            bounce: 0.5,
            hill: 0.81,
            gravity: true,
            mesh: false,
            speed: 1.0,
        }
    }
}

impl Choice {
    pub fn attracts(&self) -> bool {
        self.gravity && self.particles <= self.most()
    }

    /// The most particles that can attract each other.
    fn most(&self) -> usize {
        if self.mesh {
            MOST_WITH_MESH
        } else {
            MOST_WITH_GRAVITY
        }
    }

    fn setup(&self) -> Setup {
        Setup {
            size: side(self.particles, self.density),
            steps: STEPS,
            restitution: self.bounce,
            measure: false,
            hill: if self.attracts() { self.hill } else { 0.0 },
            contacts: true,
            push: PUSH,
        }
    }

    /// Change one value, as `--patch-set` and `--patch-at` do.
    fn set(&mut self, key: &str, value: &str) -> Option<()> {
        let number = value.parse::<f64>().ok();
        let within = |r: Range| number.filter(|x| r.contains(x));
        match key {
            "particles" => {
                let n = value.parse().ok()?;
                self.particles = (1_000..=COUNTS[7]).contains(&n).then_some(n)?;
            }
            "density" => self.density = within(DENSITY)?,
            "bounce" => self.bounce = within(BOUNCE)?,
            "hill" => self.hill = within(HILL)?,
            "speed" => self.speed = within(SPEED)?,
            "gravity" if value == "mesh" => (self.gravity, self.mesh) = (true, true),
            "gravity" => self.gravity = matches!(value, "on" | "off").then_some(value == "on")?,
            _ => return None,
        }
        Some(())
    }

    /// Estimated GPU time of a step in ms, measured on an RTX 5060 Ti
    /// (ring-patch-gravity.md, ring-patch-gpu.md, ring-patch-mesh-gpu.md).
    fn step_ms(&self) -> f64 {
        let n = self.particles as f64;
        let pull = match (self.attracts(), self.mesh) {
            (false, _) => 0.0,
            (true, false) => n * n / 3.5e8,
            (true, true) => 0.1 + 4.6e-6 * n,
        };
        0.07 + 0.9e-6 * n + pull
    }
}

/// Distance from Saturn, in km, where particles of solid ice have this Hill
/// ratio: 0.82 at 100,000 km, and in proportion (docs/RING-PATCH.md).
fn saturn_km(hill: f64) -> f64 {
    1e5 * hill / 0.82
}

/// Saturn's radius in km, and the hours one orbit takes at a distance in km.
const SATURN_KM: f64 = 60_268.0;
fn orbit_hours(km: f64) -> f64 {
    std::f64::consts::TAU * (km.powi(3) / 3.793e7).sqrt() / 3600.0
}

/// `km` in words, to the nearest thousand.
fn km_text(km: f64) -> String {
    crate::hud::count_text((km / 1e3).round() as usize * 1000)
}

/// `--patch` and its companions.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub choice: Choice,
    /// Steps to run before the first frame.
    pub warm: u32,
    /// Changes while it runs: (second, key, value). Seconds count from the
    /// start of a recording, or from the opening.
    pub changes: Vec<(f64, String, String)>,
    /// Start from this [yaw, pitch, distance].
    pub view: Option<[f32; 3]>,
}

impl Plan {
    pub const USAGE: &str = "--patch-set KEY=VALUE or --patch-at SECOND:KEY=VALUE, with \
        particles, density, bounce, hill, speed or gravity=on|off|mesh (mesh is a trial, for \
        up to 3,000,000 particles); --patch-set also takes \
        warm=STEPS and view=YAW,PITCH,DISTANCE, and --patch-at SECOND:close";

    pub fn set(&mut self, text: &str) -> Option<()> {
        let (key, value) = text.split_once('=')?;
        match key {
            "warm" => self.warm = value.parse().ok()?,
            "view" => {
                let v: Option<Vec<f32>> = value.split(',').map(|x| x.parse().ok()).collect();
                self.view = Some(v?.try_into().ok()?);
            }
            _ => self.choice.set(key, value)?,
        }
        Some(())
    }

    pub fn set_at(&mut self, text: &str) -> Option<()> {
        let (second, rest) = text.split_once(':')?;
        let (key, value) = rest.split_once('=').unwrap_or((rest, ""));
        if rest != "close" {
            Choice::default().set(key, value)?;
        }
        self.changes
            .push((second.parse().ok()?, key.into(), value.into()));
        Some(())
    }
}

pub struct PatchMode {
    pub choice: Choice,
    /// What the running patch was started with.
    started: Choice,
    patch: Patch,
    draw: PatchDraw,
    camera: Camera,
    /// The middle image of the patch, for [`Scene::home`].
    home: [i64; 2],
    paused: bool,
    /// The part of a step that has passed since the last one, 0 to 1.
    part: f64,
    /// It cannot keep up with the speed asked for.
    limited: bool,
    /// Start again before the next frame, once this one has said so.
    restart: bool,
    changes: Vec<(f64, String, String)>,
    clock: f64,
    show_hud: bool,
    seed: u64,
    exposure: f32,
    error: Option<String>,
    /// Time of every frame after the first [`SETTLE`], in ms.
    times: Vec<f64>,
    /// The graphics card's times for the parts of the last frame, and of all
    /// after the first [`SETTLE`].
    gpu: GpuTime,
    parts: Vec<Vec<(&'static str, f64)>>,
    frames: u64,
}

const HOME: Pose = Pose {
    target: glam::Vec3::ZERO,
    yaw: 0.52,
    pitch: 0.25,
    distance: 2.0,
};

fn start(ctx: &GpuContext, choice: &Choice, seed: u64) -> Result<Patch, String> {
    let setup = choice.setup();
    // It may be turned on later, so the start does not depend on gravity.
    let hill = match choice.particles {
        n if n <= choice.most() => choice.hill,
        _ => 0.0,
    };
    let (pos, vel) = scatter_start(choice.particles, setup.size, hill, seed);
    let mut patch = Patch::new(&ctx.client, setup, &pos, &vel).map_err(|e| e.to_string())?;
    patch.use_mesh(choice.mesh);
    Ok(patch)
}

/// Compile the kernels on a few particles, so that the first steps do not stall
/// the picture.
fn compile(ctx: &GpuContext) {
    let choice = Choice {
        particles: 100,
        ..Choice::default()
    };
    let mut few = start(ctx, &choice, 1).expect("a small patch");
    few.step(&ctx.client);
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

impl PatchMode {
    pub fn new(ctx: &GpuContext, surface: wgpu::TextureFormat, plan: &Plan) -> Self {
        compile(ctx);
        let seed = crate::SEED;
        let mut patch = start(ctx, &plan.choice, seed).expect("the choices are within limits");
        for k in 0..plan.warm {
            patch.step(&ctx.client);
            if k % 20 == 0 {
                cubecl::future::block_on(ctx.client.sync()).expect("sync");
            }
        }
        let mut camera = Camera::new();
        camera.goal = HOME;
        if let Some([yaw, pitch, distance]) = plan.view {
            camera.goal = Pose {
                yaw,
                pitch,
                distance,
                ..HOME
            };
        }
        camera.now = camera.goal;
        Self {
            choice: plan.choice,
            started: plan.choice,
            patch,
            draw: PatchDraw::new(ctx, surface),
            camera,
            home: [0; 2],
            paused: false,
            part: 0.0,
            limited: false,
            restart: false,
            changes: plan.changes.clone(),
            clock: 0.0,
            show_hud: true,
            seed,
            exposure: 1.0,
            error: None,
            times: Vec::new(),
            gpu: GpuTime::new(&ctx.device, &ctx.queue),
            parts: Vec::new(),
            frames: 0,
        }
    }

    /// A number or density other than the running patch's needs a new one.
    fn outdated(&self) -> bool {
        (self.choice.particles, self.choice.density)
            != (self.started.particles, self.started.density)
    }

    fn start_again(&mut self, ctx: &GpuContext) {
        self.restart = false;
        self.seed = self.seed.wrapping_add(1);
        match start(ctx, &self.choice, self.seed) {
            Ok(p) => {
                self.patch = p;
                self.started = self.choice;
                self.part = 0.0;
                self.error = None;
            }
            Err(e) => {
                self.choice = self.started;
                self.error = Some(e);
            }
        }
    }

    /// Time shown, in units of 1/(orbital rate).
    fn time(&self) -> f64 {
        (self.patch.steps_done() as f64 + self.part) * self.patch.dt()
    }

    /// Take the steps due after `real_dt` seconds.
    fn advance(&mut self, ctx: &GpuContext, real_dt: f64) {
        let before = self.time();
        let c = self.choice;
        let hill = if c.attracts() { c.hill } else { 0.0 };
        self.patch.change(hill, c.bounce, PUSH);
        self.limited = false;
        if !self.paused {
            // A hitch is not made up for.
            self.part += real_dt.min(0.1) * RATE * c.speed;
            let most = (STEP_BUDGET / c.step_ms()).floor().max(1.0);
            let steps = self.part.floor().min(most);
            for _ in 0..steps as u32 {
                self.patch.step(&ctx.client);
            }
            self.part -= steps;
            if self.part >= 1.0 {
                // A little late is only the frames' unevenness.
                self.limited = self.part > 1.5;
                self.part = 0.999;
            }
        }
        self.drift(self.time() - before);
    }

    /// Particles further out fall behind. The camera goes along with those it
    /// looks at, and is put back into the middle patch when it leaves that.
    fn drift(&mut self, passed: f64) {
        let size = self.patch.setup().size;
        let slid = 1.5 * self.time();
        let shift = slid.rem_euclid(1.0) * size;
        let unit = UNIT as f64;
        let mut goal = self.camera.goal.target.as_dvec3() * unit;
        let mut now = self.camera.now.target.as_dvec3() * unit;
        for p in [&mut goal, &mut now] {
            p.y -= 1.5 * p.x * passed;
        }
        let kx = (goal.x / size).round();
        let ky = ((goal.y + kx * shift) / size).round();
        for p in [&mut goal, &mut now] {
            p.x -= kx * size;
            p.y += kx * shift - ky * size;
        }
        self.home[0] += kx as i64;
        self.home[1] += ky as i64 + kx as i64 * slid.div_euclid(1.0) as i64;
        self.camera.goal.target = (goal / unit).as_vec3();
        self.camera.now.target = (now / unit).as_vec3();
    }

    fn key(&mut self, key: &Key) {
        let speed = &mut self.choice.speed;
        match key {
            Key::Named(NamedKey::Space) => self.paused = !self.paused,
            Key::Character(c) => match c.as_str() {
                "g" | "G" => self.choice.gravity = !self.choice.gravity,
                "r" | "R" => self.restart = true,
                "c" | "C" => self.camera.goal = HOME,
                "h" | "H" => self.show_hud = !self.show_hud,
                "[" => *speed = (*speed / 2.0).max(*SPEED.start()),
                "]" => *speed = (*speed * 2.0).min(*SPEED.end()),
                _ => {}
            },
            _ => {}
        }
    }

    /// The panels. Returns whether to go back to the big ring.
    fn ui(&mut self, ctx: &egui::Context, fps: f64) -> bool {
        let screen = ctx.content_rect();
        // Drawn even with the panels hidden.
        egui::Area::new(egui::Id::unique("patch honest"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -MARGIN])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(215))
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        if self.choice.mesh {
                            ui.label(RichText::new(TRIAL).color(WARN).strong());
                        }
                        ui.label(RichText::new(HONEST).color(WARN));
                    });
            });
        if self.restart || self.outdated() {
            egui::Area::new(egui::Id::unique("patch loading"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| ui.heading("Starting…"));
        }
        if !self.show_hud {
            return false;
        }
        let km = saturn_km(self.choice.hill);
        let mut back = false;
        egui::Window::new(RichText::new("RING PATCH").color(ACCENT).strong())
            .anchor(egui::Align2::LEFT_TOP, [MARGIN, MARGIN])
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(285.0);
                let n = crate::hud::count_text(self.started.particles);
                ui.label(format!("{fps:.0} fps  ·  {n} particles"));
                let orbits = self.time() / std::f64::consts::TAU;
                ui.label(format!("{orbits:.1} orbits since the start"));
                let here = STEPS as f64 / RATE / self.choice.speed;
                let hours = orbit_hours(km);
                let faster = two_digits(3600.0 * hours / here);
                let text = format!(
                    "One orbit takes {here:.0} s here. {} km from Saturn it takes {hours:.1} \
                     hours, so this runs about {} times faster.",
                    km_text(km),
                    crate::hud::count_text(faster),
                );
                ui.label(RichText::new(text).color(DIM).small());
                if self.limited {
                    let text = "This many particles cannot go that fast on this graphics card.";
                    ui.label(RichText::new(text).color(WARN).small());
                }
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e.as_str()).color(BAD));
                }
                back = ui.button("Back to the big ring").clicked();
            });
        egui::Window::new(RichText::new("CONTROLS").color(ACCENT).strong())
            .anchor(egui::Align2::RIGHT_TOP, [-MARGIN, MARGIN])
            .resizable(false)
            .default_width(270.0)
            // As tall as the contents, up to the scroll area's limit.
            .default_height(2000.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height((screen.height() - 2.0 * MARGIN - 62.0).max(80.0))
                    .show(ui, |ui| self.controls(ui, km));
            });
        back
    }

    fn controls(&mut self, ui: &mut egui::Ui, km: f64) {
        let title = |text: &str| RichText::new(text).color(DIM);
        let note = |ui: &mut egui::Ui, text: &str| {
            ui.label(RichText::new(text).color(DIM).small());
        };
        ui.horizontal(|ui| {
            let label = if self.paused { "Resume" } else { "Pause" };
            if ui.button(label).clicked() {
                self.paused = !self.paused;
            }
            if ui.button("Start again").clicked() {
                self.restart = true;
            }
            if ui.button("Reset view").clicked() {
                self.camera.goal = HOME;
            }
        });
        ui.add_space(6.0);
        let most = self.choice.most();
        let many = self.choice.particles > most;
        ui.add_enabled_ui(!many, |ui| {
            let mut on = self.choice.attracts();
            let text = RichText::new("Gravity between particles").strong();
            if ui.checkbox(&mut on, text).changed() {
                self.choice.gravity = on;
            }
        });
        let limit = format!(
            "Gravity works up to {} particles here.",
            crate::hud::count_text(most)
        );
        note(
            ui,
            match many {
                true => &limit,
                false => "Turn it off and on while it runs: clumps fall apart and form again.",
            },
        );
        ui.add_space(6.0);
        ui.label(title("Speed"));
        ui.add(
            egui::Slider::new(&mut self.choice.speed, SPEED)
                .logarithmic(true)
                .max_decimals(3)
                .suffix(" ×"),
        );
        ui.add_space(6.0);
        ui.label(title("Distance from the planet (Hill ratio)"));
        ui.add(egui::Slider::new(&mut self.choice.hill, HILL).max_decimals(2));
        let far = format!(
            "The reach of two particles' gravity over their size. Solid ice has this value {} km \
             from Saturn. Further out, gravity wins more easily.",
            km_text(km)
        );
        note(ui, &far);
        ui.add_space(6.0);
        ui.label(title("Bounciness"));
        ui.add(egui::Slider::new(&mut self.choice.bounce, BOUNCE).max_decimals(2));
        note(ui, "The share of its speed that a head-on pair keeps.");
        ui.add_space(6.0);
        ui.separator();
        note(ui, "These two start a new patch:");
        ui.horizontal(|ui| {
            ui.label(title("Particles"));
            egui::ComboBox::from_id_salt("patch count")
                .selected_text(crate::hud::count_text(self.choice.particles))
                .show_ui(ui, |ui| {
                    for n in COUNTS {
                        let mut text = crate::hud::count_text(n);
                        if n > most {
                            text.push_str("  (collisions only)");
                        }
                        ui.selectable_value(&mut self.choice.particles, n, text);
                    }
                });
        });
        ui.label(title("Density (optical depth)"));
        let id = ui.scope_id().with("density");
        let held: Option<f64> = ui.data(|d| d.get_temp(id));
        let mut density = held.unwrap_or(self.choice.density);
        let r = ui.add(egui::Slider::new(&mut density, DENSITY).max_decimals(2));
        // Every value is a new patch, so it waits until the slider is let go.
        if r.dragged() {
            ui.data_mut(|d| d.insert_temp(id, density));
        } else {
            ui.data_mut(|d| d.remove::<f64>(id));
            self.choice.density = density;
        }
        ui.add_space(6.0);
        ui.add(
            egui::Slider::new(&mut self.exposure, 0.3..=4.0)
                .logarithmic(true)
                .max_decimals(2)
                .text("exposure"),
        );
        ui.add_space(4.0);
        note(
            ui,
            "Drag: turn · Right drag: move · Wheel: zoom\nSpace pause · G gravity · R start again · C view\n[ ] speed · H panels",
        );
        note(
            ui,
            "Particles are drawn at the size they collide with; far away, a few larger ones stand \
             for all. Overlapping ones are pushed apart (push = 10), or they would sink into each \
             other. Colours, surfaces, light and the planet are decoration. One size, no spin or \
             friction, nothing sticks or breaks.",
        );
    }
}

/// `x` to two digits: 3,871 is 3,900.
fn two_digits(x: f64) -> usize {
    let unit = 10f64.powf(x.max(10.0).log10().floor() - 1.0);
    ((x / unit).round() * unit).round() as usize
}

/// Sleep, and then spin for the last bit, which a sleep may overshoot.
fn hold_until(then: Instant) {
    let left = then.saturating_duration_since(Instant::now());
    if left > Duration::from_millis(2) {
        std::thread::sleep(left - Duration::from_millis(2));
    }
    while Instant::now() < then {
        std::hint::spin_loop();
    }
}

impl Gfx {
    pub fn open_patch(&mut self, plan: &Plan) {
        self.patch = Some(PatchMode::new(&self.ctx, self.config.format, plan));
        self.frame_times.clear();
        self.buttons = (false, false);
        self.last_frame = Instant::now();
    }

    fn close_patch(&mut self) {
        self.patch = None;
        self.frame_times.clear();
        self.buttons = (false, false);
        // The big ring goes on from where it stood.
        self.last_frame = Instant::now();
    }

    /// Input while the patch is open.
    pub fn patch_input(&mut self, event: &WindowEvent) {
        let egui = &self.egui_ctx;
        let over_ui = egui.egui_wants_pointer_input() || egui.is_pointer_over_egui();
        let typing = egui.egui_wants_keyboard_input();
        let Some(p) = self.patch.as_mut() else { return };
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed && !over_ui;
                match button {
                    MouseButton::Left => self.buttons.0 = down,
                    MouseButton::Right | MouseButton::Middle => self.buttons.1 = down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (dx, dy) = (position.x - self.mouse.0, position.y - self.mouse.1);
                self.mouse = (position.x, position.y);
                if self.buttons.0 {
                    p.camera.orbit(dx as f32, dy as f32);
                } else if self.buttons.1 {
                    p.camera.pan(dx as f32, dy as f32);
                }
            }
            WindowEvent::Focused(false) => self.buttons = (false, false),
            WindowEvent::MouseWheel { delta, .. } if !over_ui => p.camera.zoom(match delta {
                MouseScrollDelta::LineDelta(_, y) => *y,
                MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
            }),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !typing =>
            {
                p.key(&event.logical_key);
            }
            _ => {}
        }
    }

    /// A frame of the patch, in place of `redraw`.
    pub fn redraw_patch(&mut self, el: &ActiveEventLoop, args: &Args) {
        // As for a large ring: a step is most of a frame, so the next frame
        // starts when the last one is done.
        if let Some(index) = self.in_flight.take() {
            let _ = self.ctx.device.poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            });
        }
        // A slow screen holds the frames by itself.
        let fast = self.refresh_mhz.is_none_or(|m| m > 75_000);
        let p = self.patch.as_ref().expect("the patch is open");
        if fast && !args.patch_unpaced {
            if let Some(r) = &self.record {
                // At any other pace the video would skip a frame now and then.
                hold_until(self.last_frame + r.until_next());
            } else if p.choice.step_ms() > LONG_STEP {
                hold_until(self.last_frame + FRAME);
            }
        }
        let now = Instant::now();
        let real_dt = (now - self.last_frame).as_secs_f64();
        self.last_frame = now;
        self.frames += 1;
        let p = self.patch.as_mut().expect("the patch is open");
        p.frames += 1;
        // The first two frames get everything ready. They are no frame rate.
        if p.frames > 2 {
            self.frame_stats(real_dt);
        }
        let fps = self.stats.fps;

        if self.frames == RECORD_FROM
            && let Some(plan) = args.record.clone()
        {
            let size = (self.config.width, self.config.height);
            match record::Recorder::new(plan, size, self.config.format) {
                Ok(r) => self.record = Some(r),
                Err(e) => return self.record_failed(el, e),
            }
        } else if let Some(r) = self.record.as_mut() {
            r.tick(real_dt);
        }
        let p = self.patch.as_mut().expect("the patch is open");
        if args.record.is_none() || self.record.is_some() {
            p.clock += real_dt;
        }
        let path = self.record.as_ref().and_then(|r| r.view());
        if let Some([yaw, pitch, distance, _]) = path {
            p.camera.goal = Pose {
                yaw,
                pitch,
                distance,
                ..p.camera.goal
            };
            p.camera.now = p.camera.goal;
        }
        p.show_hud &= args.record.as_ref().is_none_or(|r| r.hud);
        if p.frames > SETTLE {
            p.times.push(real_dt * 1e3);
        }
        let mut back = false;
        while let Some(k) = p.changes.iter().position(|c| c.0 <= p.clock) {
            let (_, key, value) = p.changes.remove(k);
            match key.as_str() {
                "close" => back = true,
                _ => p.choice.set(&key, &value).expect("checked when read"),
            }
        }
        p.camera.update(real_dt as f32);
        let parts = p.gpu.take();
        if p.frames > SETTLE {
            p.parts.push(parts);
        }
        let mark = |p: &mut PatchMode, name| {
            let mut enc = self.ctx.device.create_command_encoder(&Default::default());
            p.gpu.mark(&mut enc, name);
            self.ctx.queue.submit([enc.finish()]);
        };
        mark(p, "steps");
        p.advance(&self.ctx, real_dt);
        // The step can run while the panels are laid out here.
        self.ctx.client.flush().expect("flush compute");
        mark(p, "waiting for the drawing");

        let tex = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            other => {
                eprintln!("surface: {other:?}; reconfiguring");
                self.surface.configure(&self.ctx.device, &self.config);
                return;
            }
        };
        let view = tex.texture.create_view(&Default::default());
        let size = (self.config.width, self.config.height);

        let raw = self.egui_state.take_egui_input(&self.window);
        let mut out = self.egui_ctx.run_ui(raw, |ui| back |= p.ui(ui.ctx(), fps));
        self.egui_state
            .handle_platform_output(&self.window, out.platform_output);
        let jobs = self.egui_ctx.tessellate(out.shapes, out.pixels_per_point);
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in &deltas {
                self.egui_renderer
                    .update_texture(&self.ctx.device, &self.ctx.queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };

        let ahead = p.part * p.patch.dt();
        let shown = p.patch.shown(&self.ctx.client, ahead);
        let mut enc = self.ctx.device.create_command_encoder(&Default::default());
        let scene = Scene {
            shown: &shown,
            particles: p.patch.len(),
            size: p.patch.setup().size,
            camera: &p.camera,
            home: p.home,
            distance: (saturn_km(p.choice.hill) / SATURN_KM) as f32,
            exposure: p.exposure,
        };
        p.draw.encode(
            &self.ctx,
            &mut self.renderer,
            &mut enc,
            &view,
            size,
            &scene,
            &mut p.gpu,
        );
        p.gpu.mark(&mut enc, "panels");
        self.egui_renderer.update_buffers(
            &self.ctx.device,
            &self.ctx.queue,
            &mut enc,
            &jobs,
            &screen,
        );
        {
            let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.egui_renderer
                .render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        let shot = args
            .screenshot
            .as_ref()
            .filter(|_| self.frames >= args.screenshot_after)
            .map(|path| {
                let picture = bench::encode_capture(&self.ctx.device, &mut enc, &tex.texture);
                (path, picture)
            });
        let recorded = self
            .record
            .as_mut()
            .is_some_and(|r| r.capture(&self.ctx.device, &mut enc, &tex.texture));
        let p = self.patch.as_mut().expect("the patch is open");
        p.gpu.end(&mut enc);
        self.in_flight = Some(self.ctx.queue.submit([enc.finish()]));
        p.gpu.after_submit();
        for id in out.textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }
        self.window.pre_present_notify();
        self.ctx.queue.present(tex);
        let _ = self.ctx.device.poll(wgpu::PollType::Poll);

        let mut done = args.frames.is_some_and(|n| self.frames >= n);
        if let Some(r) = self.record.as_mut() {
            if recorded {
                r.after_submit();
            }
            let ended = match r.collect() {
                Ok(()) if r.done() => r.finish(&self.ctx.device).map(Some),
                other => other.map(|()| None),
            };
            match ended {
                Ok(None) => {}
                Ok(Some(text)) => {
                    eprintln!("{text}");
                    done = true;
                }
                Err(e) => return self.record_failed(el, e),
            }
        }
        if let Some((path, picture)) = shot {
            bench::save_capture(&self.ctx.device, picture, path, self.config.format);
            eprintln!("saved {}", path.display());
            done = true;
        }
        if done {
            self.report_patch();
            el.exit();
            return;
        }
        let p = self.patch.as_mut().expect("the patch is open");
        if back {
            self.close_patch();
        } else if p.restart || p.outdated() {
            p.start_again(&self.ctx);
            self.last_frame = Instant::now();
        }
    }

    /// Frame times of a scripted run.
    fn report_patch(&mut self) {
        let Some(p) = self.patch.as_mut() else { return };
        p.times.sort_by(f64::total_cmp);
        eprintln!(
            "ring patch: {} particles, gravity {}, {} steps, {} images, {} spheres, {}x{}",
            p.patch.len(),
            if p.choice.attracts() { "on" } else { "off" },
            p.patch.steps_done(),
            p.draw.drawn.0,
            p.draw.drawn.1,
            self.config.width,
            self.config.height,
        );
        let q = |f: f64| p.times[(p.times.len() as f64 * f) as usize];
        if let Some(worst) = p.times.last() {
            eprintln!(
                "after the first {SETTLE} frames: mean {:.2} ms, median {:.2}, p95 {:.2}, p99 {:.2}, longest {worst:.2} over {} frames",
                p.times.iter().sum::<f64>() / p.times.len() as f64,
                q(0.5),
                q(0.95),
                q(0.99),
                p.times.len()
            );
        }
        let names: Vec<&str> = p.parts.last().into_iter().flatten().map(|t| t.0).collect();
        let median = |name: &str| {
            let each = p.parts.iter().map(|f| f.iter().find(|t| t.0 == name));
            let mut all: Vec<f64> = each.map(|t| t.map_or(0.0, |t| t.1)).collect();
            all.sort_by(f64::total_cmp);
            format!("{name} {:.2}", all[all.len() / 2])
        };
        let all: Vec<String> = names.into_iter().map(median).collect();
        eprintln!("on the graphics card, median ms: {}", all.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_read_and_checked() {
        let mut p = Plan::default();
        assert_eq!(p.set("particles=5000"), Some(()));
        assert_eq!(p.set("gravity=off"), Some(()));
        assert_eq!(p.set("view=0.1,0.2,0.3"), Some(()));
        assert_eq!(p.set_at("2.5:gravity=on"), Some(()));
        assert_eq!(p.set_at("4:close"), Some(()));
        assert!(!p.choice.attracts() && p.choice.particles == 5000);
        for bad in ["density=3", "gravity=maybe", "colour=1", "particles=9", "x"] {
            assert_eq!(p.set(bad), None, "{bad}");
            assert_eq!(p.set_at(&format!("1:{bad}")), None, "{bad}");
        }
    }

    /// More particles than gravity can take turn it off, and fewer bring it
    /// back.
    #[test]
    fn gravity_depends_on_the_number() {
        let mut c = Choice::default();
        assert!(c.attracts() && c.setup().hill == 0.81);
        c.particles = 1_000_000;
        assert!(!c.attracts() && c.setup().hill == 0.0);
        c.particles = 5_000;
        assert!(c.attracts());
    }

    /// The mesh is a trial: off unless asked for, and then for more particles.
    #[test]
    fn the_mesh_takes_more_particles() {
        assert!(!Choice::default().mesh);
        let mut p = Plan::default();
        assert_eq!(p.set("particles=1000000"), Some(()));
        assert!(!p.choice.attracts());
        assert_eq!(p.set("gravity=mesh"), Some(()));
        assert!(p.choice.attracts() && p.choice.mesh);
        assert_eq!(p.set("gravity=off"), Some(()));
        assert!(!p.choice.attracts());
        assert_eq!(p.set("gravity=on"), Some(()));
        assert!(p.choice.attracts() && p.choice.mesh);
    }

    /// About 9 hours at 100,000 km from Saturn.
    #[test]
    fn an_orbit_at_saturn() {
        assert!((orbit_hours(1e5) - 8.96).abs() < 0.05);
        assert_eq!(two_digits(3871.0), 3900);
    }
}
