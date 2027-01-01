//! A star by itself, to look at from everywhere: `--sun`. `sun.rs` draws it.
//! Nothing here is simulated.

use crate::frame_log::{self, At, What};
use crate::gpu_time::GpuTime;
use crate::hud::{ACCENT, DIM, count_text};
use crate::render::{DEPTH_FORMAT, FrameUniform, HDR_FORMAT};
use crate::sun::extreme::{self, Eruption, Extreme, Finish, Moment};
use crate::sun::{self, Depth, Grade, Pipes, Screen, Seen, Spread, Star, Sun, View, place};
use crate::sun_film;
use crate::{Args, Gfx, Pressed, bench, picture, pressed};
use egui::{Color32, RichText};
use glam::{DMat3, DQuat, DVec3, Mat4, Vec3};
use std::collections::VecDeque;
use std::sync::{Arc, mpsc};
use std::time::Instant;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

/// Tangent of half the field of view, up: 38 degrees, as everywhere here.
const TAN: f64 = 0.344_327_6;
/// Height above the surface in radii: at the start, where the disc fills most of
/// the picture, the least, 35,000 km above the Sun, and the most, 40 times as
/// far as the Earth.
const HOME: f64 = 2.35;
const LOWEST: f64 = 0.05;
const HIGHEST: f64 = 8_600.0;
/// The time the graphics card may take for a frame of it, in milliseconds.
const ENOUGH: f64 = 11.0;

/// Stars to choose from, by the keys 1, 2, 3.
const STARS: [(&str, &str); 3] = [
    ("The Sun", "5,772 K"),
    ("Half a Sun", "3,660 K"),
    ("A Wolf-Rayet star", "52,000 K, 7.7 Suns wide"),
];

fn star(which: usize) -> Star {
    match which {
        0 => Star::sun(),
        1 => Star::half(),
        _ => Star::wolf_rayet(),
    }
}

/// A copy of the program with this name opens the star when it is asked for
/// nothing else, and one that also has "extreme" in its name with that grade.
const NAME: &str = "cosmos-sun";

/// What to show for these arguments if the program's name says so.
pub fn unasked(arguments: &[String]) -> Option<Plan> {
    let own = std::env::current_exe().ok()?;
    let name = own.file_stem()?.to_str()?;
    (name.starts_with(NAME) && arguments.is_empty()).then(|| Plan {
        extreme: name.contains("extreme"),
        ..Plan::default()
    })
}

/// What `--sun` and its keys ask for.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub star: usize,
    /// As the eye sees it.
    pub eye: bool,
    /// Start with the flight from a dot to the surface.
    pub fly: bool,
    /// Start at this height, in radii, and tipped up by so many degrees.
    pub height: Option<f64>,
    pub tip: Option<f64>,
    /// Which grade to take instead of the measured one: `fine` or `plain`.
    pub grade: Option<Grade>,
    /// Draw for this moment of the flight only, in seconds.
    pub at: Option<f64>,
    /// Start with the grade above the others.
    pub extreme: bool,
    /// Start with an eruption that began so many minutes ago.
    pub burst: Option<f64>,
}

impl Plan {
    pub const USAGE: &str = "--sun-set star=1|2|3, eye=1, fly=1, high=RADII, tip=DEGREES, \
                             at=SECOND of the flight, grade=fine|plain|extreme or \
                             burst=MINUTES since an eruption began";

    pub fn set(&mut self, text: &str) -> Option<()> {
        let (key, value) = text.split_once('=')?;
        let number = value.parse::<f64>();
        match key {
            "star" => {
                let k = value.parse::<usize>().ok()?.checked_sub(1)?;
                self.star = Some(k).filter(|k| *k < STARS.len())?;
            }
            "eye" => self.eye = number.ok()? > 0.0,
            "fly" => self.fly = number.ok()? > 0.0,
            "high" => self.height = Some(number.ok()?),
            "tip" => self.tip = Some(number.ok()?),
            "at" => self.at = Some(number.ok()?),
            "burst" => self.burst = Some(number.ok()?),
            "grade" if value == "extreme" => self.extreme = true,
            "grade" => {
                self.grade = Some(match value {
                    "fine" => Grade::FINE,
                    "plain" => Grade::PLAIN,
                    _ => return None,
                });
            }
            _ => return None,
        }
        Some(())
    }
}

/// Where the camera is.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// Turns the picture's axes, x to the right, y up and z towards the eye, to
    /// the star's. The eye is above the star's middle along its z.
    pub round: DQuat,
    /// Height above the surface over the star's radius.
    pub high: f64,
    /// How far the view is tipped up from straight down, in radians.
    pub tip: f64,
}

/// Above a place on the star, with north up, turned by `turn` degrees.
fn above(lon: f64, lat: f64, turn: f64) -> DQuat {
    let back = place(lon, lat);
    let right = DVec3::Z.cross(back).normalize();
    let up = back.cross(right);
    DQuat::from_mat3(&DMat3::from_cols(right, up, back)) * DQuat::from_rotation_z(turn.to_radians())
}

/// What is worth going to: the first group of spots, by longitude and latitude.
fn sights(star: &Star) -> (f64, f64) {
    star.spots.first().map_or((14.0, 17.0), |s| {
        let n = s.at.normalize();
        (n.y.atan2(n.x).to_degrees(), n.z.asin().to_degrees())
    })
}

impl Pose {
    /// The whole disc.
    pub fn home(star: &Star) -> Self {
        Self {
            round: above(0.0, 5.0, 8.0),
            high: if star.wind { 4.2 } else { HOME },
            tip: 0.0,
        }
    }

    /// The loops over the first group of spots, from low above the ground.
    pub fn edge(star: &Star) -> Self {
        let (lon, lat) = sights(star);
        Self {
            round: above(lon - 6.5, lat - 21.5, 5.0),
            high: if star.wind { 1.2 } else { 0.085 },
            tip: if star.wind { 0.3 } else { 64f64.to_radians() },
        }
    }

    /// A share `a` of the way to `to`.
    fn toward(&self, to: &Pose, a: f64) -> Pose {
        Pose {
            round: self.round.slerp(to.round, a).normalize(),
            high: (self.high.ln() + (to.high.ln() - self.high.ln()) * a).exp(),
            tip: self.tip + (to.tip - self.tip) * a,
        }
    }

    /// The eye in the star's radii, and right and up of the picture, all along
    /// the star's axes.
    pub fn axes(&self) -> (DVec3, DVec3, DVec3) {
        let eye = self.round * DVec3::Z * (1.0 + self.high);
        let look = self.round * DQuat::from_rotation_x(self.tip);
        (eye, look * DVec3::X, look * DVec3::Y)
    }

    /// Drag the star by so many pixels in a picture of so many lines: what is
    /// under the pointer follows it.
    fn drag(&mut self, dx: f64, dy: f64, lines: f64) {
        let way = 2.0 * TAN / lines * self.high;
        let (dx, dy) = (dx * way.min(0.006), dy * way.min(0.006));
        let turn = DQuat::from_rotation_y(-dx) * DQuat::from_rotation_x(-dy);
        self.round = (self.round * turn).normalize();
    }

    /// Look around: tip the view up or down, and turn on the spot.
    fn look(&mut self, dx: f64, dy: f64, lines: f64) {
        let way = 2.0 * TAN / lines;
        self.tip = (self.tip + dy * way).clamp(-0.3, 1.75);
        // Straight down there is only a turn of the picture.
        let way = way / self.tip.sin().abs().max(0.35);
        self.round = (self.round * DQuat::from_rotation_z(dx * way)).normalize();
    }

    fn zoom(&mut self, steps: f64, lowest: f64) {
        self.high = (self.high * 0.88f64.powf(steps)).clamp(lowest, HIGHEST);
    }
}

/// Length of the flight, in seconds.
pub const FLIGHT: f64 = 26.0;

/// Where the flight from a dot to the surface is after so many seconds.
pub fn flight(star: &Star, second: f64) -> Pose {
    let (lon, lat) = sights(star);
    // Second, the way round from the spots in degrees, a turn, height and tip.
    // The wind of a Wolf-Rayet star is no place to go into.
    let key = |second: f64, dx: f64, dy: f64, turn: f64, high: f64, tip: f64| {
        let pose = Pose {
            round: above(lon + dx, lat + dy, turn),
            high: if star.wind { high + 1.1 } else { high },
            tip: if star.wind { 0.3 * tip } else { tip },
        };
        (second, pose)
    };
    let keys: [(f64, Pose); 6] = [
        key(0.0, -60.0, -15.0, 12.0, 4_700.0, 0.0),
        key(9.0, -36.0, -14.0, 10.0, HOME, 0.0),
        key(13.0, -22.0, -11.0, 6.0, 1.5, 0.0),
        key(18.0, 0.0, 0.0, 0.0, 0.16, 0.02),
        key(22.0, -4.0, -13.0, 3.0, 0.10, 0.75),
        (FLIGHT, Pose::edge(star)),
    ];
    let t = second.clamp(0.0, FLIGHT);
    let k = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(4);
    // A curve through the keys without a jump in speed, one number at a time.
    let through = |f: &dyn Fn(&Pose) -> f64| {
        let at = |i: usize| (keys[i].0, f(&keys[i].1));
        let slope = |i: usize| {
            if i == 0 || i == keys.len() - 1 {
                return 0.0;
            }
            let (a, b, c) = (at(i - 1), at(i), at(i + 1));
            let (d, e) = ((b.1 - a.1) / (b.0 - a.0), (c.1 - b.1) / (c.0 - b.0));
            // No overshoot (Fritsch and Carlson).
            if d * e <= 0.0 {
                0.0
            } else {
                2.0 * d * e / (d + e)
            }
        };
        let (a, b) = (at(k), at(k + 1));
        let long = b.0 - a.0;
        let u = (t - a.0) / long;
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * a.1
            + (u3 - 2.0 * u2 + u) * long * slope(k)
            + (3.0 * u2 - 2.0 * u3) * b.1
            + (u3 - u2) * long * slope(k + 1)
    };
    let part = |i: usize| through(&|p: &Pose| near(p.round, keys[0].1.round).to_array()[i]);
    Pose {
        round: DQuat::from_array([0, 1, 2, 3].map(part)).normalize(),
        high: through(&|p: &Pose| p.high.ln()).exp(),
        tip: through(&|p: &Pose| p.tip),
    }
}

/// The one of `q` and `-q`, the same turn, that is closer to `to`.
fn near(q: DQuat, to: DQuat) -> DQuat {
    if q.dot(to) < 0.0 { -q } else { q }
}

struct Targets {
    size: (u32, u32),
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct SunMode {
    pipes: Arc<Pipes>,
    /// Whether the grade "Extreme" is asked for, what draws it, and where that
    /// comes from when it is made: beside the window, which goes on.
    wanted: bool,
    extreme: Option<Extreme>,
    coming: Option<mpsc::Receiver<Extreme>>,
    window: wgpu::TextureFormat,
    /// The grade was asked for and not measured.
    fixed: bool,
    /// The eruption that a key asked for.
    eruption: Option<Eruption>,
    screen: Screen,
    spread: Spread,
    sun: Sun,
    which: usize,
    grade: Grade,
    targets: Option<Targets>,
    clock: GpuTime,
    /// Milliseconds the card took for the last frames of it.
    took: VecDeque<f64>,
    goal: Pose,
    now: Pose,
    /// Seconds into the flight, while it lasts.
    flight: Option<f64>,
    /// Minutes on the surface, how many pass in a second, and whether they do.
    minutes: f64,
    speed: f64,
    paused: bool,
    /// As the eye sees it: what is asked for, and how far it is there.
    eye: bool,
    eye_now: f64,
    said: bool,
    show_hud: bool,
    begun: Instant,
}

const REVERSED: Depth = Depth {
    format: DEPTH_FORMAT,
    compare: wgpu::CompareFunction::GreaterEqual,
};

impl SunMode {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        window: wgpu::TextureFormat,
        plan: &Plan,
    ) -> Self {
        let pipes = Arc::new(Pipes::new(device, queue, HDR_FORMAT, REVERSED));
        let grade = plan.grade.unwrap_or_else(|| pipes.grade());
        eprintln!("noise in {:.1} ms: {grade:?}", pipes.took);
        let own = star(plan.star);
        let mut pose = Pose::home(&own);
        if let Some(high) = plan.height {
            pose.high = high.max(LOWEST);
        }
        if let Some(tip) = plan.tip {
            pose.tip = tip.to_radians();
        }
        if let Some(at) = plan.at {
            pose = flight(&own, at);
        }
        Self {
            screen: Screen::new(device, &pipes, window),
            spread: Spread::default(),
            sun: Sun::new(device, queue, &pipes, own, grade),
            which: plan.star,
            grade,
            targets: None,
            clock: GpuTime::new(device, queue),
            took: VecDeque::new(),
            goal: pose,
            now: pose,
            flight: plan.fly.then_some(0.0),
            minutes: 100.0,
            speed: 1.0,
            paused: false,
            eye: plan.eye,
            eye_now: plan.eye as u32 as f64,
            said: false,
            show_hud: true,
            begun: Instant::now(),
            pipes,
            wanted: plan.extreme,
            fixed: plan.grade.is_some(),
            extreme: None,
            coming: None,
            window,
            eruption: None,
        }
        .with(plan)
    }

    fn with(mut self, plan: &Plan) -> Self {
        if let Some(since) = plan.burst {
            self.burst();
            if let Some(e) = &mut self.eruption {
                e.began -= since;
            }
        }
        self
    }

    /// An eruption at the edge that is seen, across the line of sight. Over
    /// spots, if there are some near.
    fn burst(&mut self) {
        let (eye, right, up) = self.now.axes();
        let star = &self.sun.star;
        if star.wind {
            return;
        }
        let ahead = up.cross(right);
        let e = eye.normalize();
        let aside = (ahead - e * ahead.dot(e)).normalize_or(up);
        // Where the ground ends in the picture, and a little before it.
        let edge = (1.0 / (1.0 + self.now.high)).acos() - 0.012;
        let at = e * edge.cos() + aside * edge.sin();
        let near = star
            .spots
            .iter()
            .map(|s| s.group)
            .max()
            .map_or(0, |n| n + 1);
        let groups = (0..near).map(|g| Eruption::over(star, g, self.minutes, 1.0));
        let near = groups.max_by(|a, b| a.at.dot(at).total_cmp(&b.at.dot(at)));
        let at = near.map_or(at, |g| if g.at.dot(at) > 0.985 { g.at } else { at });
        self.eruption = Some(Eruption::new(at, aside.cross(e), self.minutes, 1.0));
    }

    /// Have the grade "Extreme" made when it is asked for, and take it when it
    /// is there.
    fn reach(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if let Some(Ok(done)) = self.coming.as_ref().map(|c| c.try_recv()) {
            self.extreme = Some(done);
            self.coming = None;
            self.took.clear();
        }
        let there = self.extreme.is_some() || self.coming.is_some();
        if !self.wanted || there || self.sun.star.wind {
            return;
        }
        // The measured grade is the coarse one on a quick card that was busy at
        // the start. This one is for a card of its own, and paints finely there.
        let own_card = device.adapter_info().device_type == wgpu::DeviceType::DiscreteGpu;
        if own_card && !self.fixed && self.grade.map < Grade::FINE.map {
            self.grade = Grade::FINE;
            self.sun = Sun::new(
                device,
                queue,
                &self.pipes,
                self.sun.star.clone(),
                self.grade,
            );
        }
        let (to, coming) = mpsc::channel();
        let (device, queue) = (device.clone(), queue.clone());
        let (pipes, star, window) = (self.pipes.clone(), self.sun.star.clone(), self.window);
        std::thread::spawn(move || {
            let card = (&device, &queue);
            let live = Finish::LIVE;
            // Nobody may be waiting any more.
            let _ = to.send(Extreme::new(
                card,
                &pipes,
                HDR_FORMAT,
                REVERSED,
                window,
                (&star, &|| {}),
                live,
            ));
        });
        self.coming = Some(coming);
    }

    /// Whether this frame is drawn with the grade "Extreme".
    fn above(&self) -> bool {
        self.wanted && self.extreme.is_some()
    }

    fn choose(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, which: usize) {
        if which != self.which {
            self.which = which;
            self.sun = Sun::new(device, queue, &self.pipes, star(which), self.grade);
            self.took.clear();
            (self.extreme, self.coming, self.eruption) = (None, None, None);
            (self.goal, self.flight) = (Pose::home(&self.sun.star), None);
        }
    }

    fn lowest(&self) -> f64 {
        if self.sun.star.wind { 0.9 } else { LOWEST }
    }

    fn step(&mut self, dt: f64) {
        if let Some(t) = &mut self.flight {
            *t += dt;
            let pose = flight(&self.sun.star, *t);
            (self.goal, self.now) = (pose, pose);
            if *t >= FLIGHT {
                self.flight = None;
            }
        }
        self.goal.high = self.goal.high.max(self.lowest());
        // As the ring's camera: 14 times a second closer by a factor of e.
        self.now = self.now.toward(&self.goal, 1.0 - (-14.0 * dt).exp());
        self.now.high = self.now.high.max(self.lowest());
        if !self.paused {
            self.minutes += dt * self.speed;
        }
        let to = self.eye as u32 as f64;
        self.eye_now += (to - self.eye_now).clamp(-1.6 * dt, 1.6 * dt);
    }

    /// Fewer pixels for the surface if the card is slow, by the time it took.
    fn pace(&mut self) {
        let parts = self.clock.take();
        if parts.is_empty() {
            return;
        }
        // Only the first sample of a picture is timed.
        let samples = match (self.above(), &self.extreme) {
            (true, Some(x)) => x.finish.samples,
            _ => 1,
        };
        let one: f64 = parts.iter().map(|p| p.1).sum();
        self.took.push_back(one * samples as f64);
        if self.took.len() < 40 {
            return;
        }
        let mut all: Vec<f64> = self.took.iter().copied().collect();
        all.sort_by(f64::total_cmp);
        let usual = all[all.len() / 2];
        if self.above() {
            let x = self.extreme.as_mut().expect("it is there");
            if x.finish.pace(usual, ENOUGH) {
                self.took.clear();
            } else {
                self.took.pop_front();
            }
            return;
        }
        const SHARES: [f32; 4] = [1.0, 0.75, 0.55, 0.4];
        let k = SHARES.iter().position(|s| *s <= self.grade.share);
        let k = k.unwrap_or(0);
        let next = if usual > ENOUGH && k + 1 < SHARES.len() {
            k + 1
        } else if usual < 0.3 * ENOUGH && k > 0 {
            k - 1
        } else {
            self.took.pop_front();
            return;
        };
        self.grade.share = SHARES[next];
        self.sun.set_share(self.grade.share);
        self.took.clear();
    }

    /// The camera's view, for the star's own axes and the stars behind it.
    fn view(&self, size: (u32, u32)) -> (View, DVec3) {
        let (eye, right, up) = self.now.axes();
        let r = self.sun.star.radius;
        let tan = [TAN * size.0 as f64 / size.1 as f64, TAN];
        let near = (0.02 * self.now.high.min(1.0) * r).max(0.1);
        let view = View {
            right,
            up,
            tan,
            size,
            clip: sun::endless(right, up, tan, near),
            unit: 1.0,
        };
        (view, -eye * r)
    }

    fn fit(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let make = |format, usage| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("star"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        self.targets = Some(Targets {
            size,
            hdr: make(HDR_FORMAT, wgpu::TextureUsages::TEXTURE_BINDING),
            depth: make(DEPTH_FORMAT, wgpu::TextureUsages::empty()),
        });
    }

    fn ui(&mut self, ui: &egui::Context, fps: f64) {
        let (name, what) = STARS[self.which];
        egui::Area::new(egui::Id::unique("star's name"))
            .anchor(egui::Align2::LEFT_BOTTOM, [22.0, -18.0])
            .show(ui, |ui| {
                ui.set_max_width(520.0);
                let label = RichText::new(name)
                    .size(22.0)
                    .color(Color32::from_gray(235));
                let label = egui::Label::new(label).sense(egui::Sense::click());
                let label = ui
                    .add(label)
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if label.clicked() {
                    self.said ^= true;
                }
                if self.said {
                    let honest = match (self.which, self.eye) {
                        (2, _) => sun::HONEST_WIND,
                        (_, true) => sun::HONEST_EYE,
                        _ if self.above() => extreme::HONEST,
                        (0, _) => sun::HONEST_SUN,
                        _ => sun::HONEST,
                    };
                    ui.label(RichText::new(honest).color(Color32::from_gray(190)));
                }
            });
        if !self.show_hud {
            return;
        }
        egui::Window::new(RichText::new("A STAR").color(ACCENT).strong())
            .anchor(egui::Align2::LEFT_TOP, [14.0, 14.0])
            .resizable(false)
            .show(ui, |ui| {
                ui.set_max_width(250.0);
                let km = self.now.high * self.sun.star.radius * sun::KM;
                let far = match km {
                    x if x > 3e7 => format!("{:.2} au", x / 1.495_979e8),
                    x => format!("{} km", count_text(x as usize)),
                };
                ui.label(format!("{fps:.0} fps  ·  {what}"));
                ui.label(format!("{far} above it"));
                ui.checkbox(&mut self.eye, "As the eye sees it  (V)");
                if !self.sun.star.wind {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.wanted, "Extreme  (X)");
                        if self.wanted && self.extreme.is_none() {
                            ui.label(RichText::new("one moment").color(DIM).small());
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button("Fly there  (F)").clicked() {
                        self.flight = Some(0.0);
                    }
                    if ui.button("Its edge  (E)").clicked() {
                        (self.goal, self.flight) = (Pose::edge(&self.sun.star), None);
                    }
                });
                if self.above() && ui.button("An eruption  (B)").clicked() {
                    self.burst();
                }
                let keys = "1, 2, 3: other stars. Drag: around it. Wheel: nearer. Right drag: \
                            look around. C: back. Space: stop. [ ]: slower, faster. H: hide \
                            this. A click on the name says what is true. Esc: to the ring.";
                ui.label(RichText::new(keys).color(DIM).small());
            });
    }

    fn encode(
        &mut self,
        gfx: (&wgpu::Device, &wgpu::Queue),
        enc: &mut wgpu::CommandEncoder,
        renderer: &mut crate::render::Renderer,
        window: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let (device, queue) = gfx;
        self.reach(device, queue);
        if self.above() {
            self.encode_above(gfx, renderer, window, size);
            return;
        }
        (self.sun.flare, self.sun.alive) = (None, false);
        self.fit(device, size);
        let (view, middle) = self.view(size);
        let seen = Seen {
            view: &view,
            middle,
            turn: DQuat::IDENTITY,
            minutes: self.minutes,
            eye: self.eye_now,
            light: None,
            outshine: 1.0,
        };
        let t = self.targets.as_ref().expect("made");
        behind(renderer, queue, enc, &t.hdr, &t.depth, &view);
        self.clock.mark(enc, "star");
        self.sun.prepare(device, queue, enc, &self.pipes, &seen);
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("star"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.sun.draw(&self.pipes, &mut pass);
        }
        self.spread.encode(device, enc, &self.pipes, &t.hdr, size);
        self.clock.end(enc);
        self.screen.encode(device, enc, &self.pipes, &t.hdr, window);
    }

    /// The same with the grade "Extreme", which hands its work to the card
    /// itself.
    fn encode_above(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        renderer: &mut crate::render::Renderer,
        window: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let (view, middle) = self.view(size);
        let now = Moment {
            view,
            middle,
            minutes: self.minutes,
            eye: self.eye_now,
            light: None,
            outshine: 1.0,
        };
        let eruption = self.eruption.filter(|e| e.seen(self.minutes));
        let x = self.extreme.as_mut().expect("it is there");
        x.pace = self.speed;
        x.picture(
            (device, queue),
            &self.pipes,
            &mut self.sun,
            &|_| now,
            eruption.as_slice(),
            &mut |enc, hdr, depth, view| behind(renderer, queue, enc, hdr, depth, view),
            Some(&mut self.clock),
            window,
        );
    }
}

/// The real stars, behind it. There is no planet here: it is far too small to
/// be seen.
fn behind(
    renderer: &mut crate::render::Renderer,
    queue: &wgpu::Queue,
    enc: &mut wgpu::CommandEncoder,
    hdr: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    view: &View,
) {
    let frame = FrameUniform {
        view_proj: sky(view.right, view.up, view.tan),
        right: view.right.as_vec3(),
        up: view.up.as_vec3(),
        viewport: [view.size.0 as f32, view.size.1 as f32],
        sprite_px: 1.0,
        tau: 0.0,
        intensity: 1.0,
        color_mode: 0.0,
        color_gain: 1.0,
        exposure: 1.0,
        line: [0.0; 4],
        light: 0.0,
    };
    let nowhere = [0.0, 0.0, 1e3];
    renderer.encode_backdrop(queue, enc, hdr, depth, &frame, nowhere, 1e-6, 0.0);
}

/// Draw a film without a window.
pub fn film(plan: &sun_film::Plan) -> Result<(), String> {
    let ctx = cosmos_gpu::GpuContext::new().map_err(|e| e.to_string())?;
    let (device, queue) = (&ctx.device, &ctx.queue);
    let mut renderer = crate::render::Renderer::new(device, queue, sun_film::FORMAT);
    let grade = Grade {
        map: plan.map,
        // In pieces that a slow card can take one after the other.
        tiles: 24,
        ..Grade::FINE
    };
    let finish = Finish {
        samples: plan.samples,
        gas: plan.gas,
        ..Finish::FILM
    };
    let pipes = Pipes::new(device, queue, HDR_FORMAT, REVERSED);
    let size = (plan.lines * 16 / 9, plan.lines);
    let card = (device, queue);
    let mut studio = sun_film::Studio::new(
        card,
        pipes,
        (REVERSED, HDR_FORMAT),
        Star::sun(),
        grade,
        finish,
        size,
    );
    let mut stars =
        |enc: &mut wgpu::CommandEncoder,
         hdr: &wgpu::TextureView,
         depth: &wgpu::TextureView,
         view: &View| behind(&mut renderer, queue, enc, hdr, depth, view);
    sun_film::run(plan, &mut studio, &mut stars).map(|_| ())
}

/// A view-projection for what is infinitely far away, as `Renderer` wants it.
fn sky(right: DVec3, up: DVec3, tan: [f64; 2]) -> Mat4 {
    let ahead = up.cross(right).as_vec3();
    let view = crate::camera::look_at(Vec3::ZERO, ahead, up.as_vec3());
    let fov = 2.0 * tan[1].atan() as f32;
    crate::camera::perspective(fov, (tan[0] / tan[1]) as f32, 0.01) * view
}

impl Gfx {
    pub fn open_sun(&mut self, made: SunMode) {
        self.sun = Some(made);
        self.window.set_title("Cosmos Engine · a star");
        self.frame_times.clear();
        self.buttons = (false, false);
        self.last_frame = Instant::now();
    }

    fn close_sun(&mut self) {
        self.sun = None;
        self.window.set_title("Cosmos Engine · ring");
        self.frame_times.clear();
        self.last_frame = Instant::now();
    }

    pub fn sun_input(&mut self, event: &WindowEvent) {
        let egui = &self.egui_ctx;
        let over_ui = egui.egui_wants_pointer_input() || egui.is_pointer_over_egui();
        let typing = egui.egui_wants_keyboard_input();
        let lines = self.config.height as f64;
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let Some(s) = self.sun.as_mut() else { return };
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
                    s.flight = None;
                    s.goal.drag(dx, dy, lines);
                } else if self.buttons.1 {
                    s.flight = None;
                    s.goal.look(dx, dy, lines);
                }
            }
            WindowEvent::Focused(false) => self.buttons = (false, false),
            WindowEvent::MouseWheel { delta, .. } if !over_ui => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
                };
                s.flight = None;
                let lowest = s.lowest();
                s.goal.zoom(steps, lowest);
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !typing =>
            {
                let Pressed::Key(key) = pressed(&event.logical_key, self.held, event.repeat) else {
                    return;
                };
                match key {
                    Key::Named(NamedKey::Space) => s.paused ^= true,
                    Key::Named(NamedKey::Escape) => self.close_sun(),
                    Key::Character(c) => match c.as_str() {
                        "1" => s.choose(device, queue, 0),
                        "2" => s.choose(device, queue, 1),
                        "3" => s.choose(device, queue, 2),
                        "v" | "V" => s.eye ^= true,
                        "f" | "F" => s.flight = Some(0.0),
                        "e" | "E" => (s.goal, s.flight) = (Pose::edge(&s.sun.star), None),
                        "c" | "C" => (s.goal, s.flight) = (Pose::home(&s.sun.star), None),
                        "h" | "H" => s.show_hud ^= true,
                        "x" | "X" => s.wanted ^= true,
                        "b" | "B" if s.above() => s.burst(),
                        "[" => s.speed = (s.speed / 2.0).max(1.0 / 64.0),
                        "]" => s.speed = (s.speed * 2.0).min(16.0),
                        _ => {}
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A frame of the star, in place of `redraw`.
    pub fn redraw_sun(&mut self, el: &ActiveEventLoop, args: &Args) {
        // The next frame starts when the last one is done.
        if let Some(index) = self.in_flight.take() {
            let _ = self.ctx.device.poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            });
        }
        frame_log::now(At::Steps);
        let now = Instant::now();
        let real_dt = (now - self.last_frame).as_secs_f64();
        self.last_frame = now;
        self.frames += 1;
        self.frame_stats(real_dt);
        let fps = self.stats.fps;
        let size = (self.config.width, self.config.height);
        let s = self.sun.as_mut().expect("the star is open");
        s.pace();
        s.step(real_dt.min(0.1));

        frame_log::now(At::Screen);
        let Some(tex) = picture(&self.surface, &self.ctx, &self.config) else {
            return;
        };
        let view = tex.texture.create_view(&Default::default());
        frame_log::now(At::Hud);
        let raw = self.egui_state.take_egui_input(&self.window);
        let mut out = self.egui_ctx.run_ui(raw, |ui| s.ui(ui.ctx(), fps));
        self.egui_state
            .handle_platform_output(&self.window, out.platform_output);
        let jobs = self
            .egui_ctx
            .tessellate(crate::bench::panels(out.shapes), out.pixels_per_point);
        frame_log::now(At::Encode);
        for (id, deltas) in out.textures_delta.set.drain() {
            frame_log::note(What::Letters);
            for delta in &deltas {
                self.egui_renderer
                    .update_texture(&self.ctx.device, &self.ctx.queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let mut enc = device.create_command_encoder(&Default::default());
        s.encode((device, queue), &mut enc, &mut self.renderer, &view, size);
        self.egui_renderer
            .update_buffers(device, queue, &mut enc, &jobs, &screen);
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
            .map(|path| (path, bench::encode_capture(device, &mut enc, &tex.texture)));
        frame_log::now(At::Submit);
        self.in_flight = Some(queue.submit([enc.finish()]));
        s.clock.after_submit();
        for id in out.textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }
        frame_log::now(At::Present);
        self.window.pre_present_notify();
        queue.present(tex);
        frame_log::shown();
        frame_log::now(At::Deeds);
        let mut done = args.frames.is_some_and(|n| self.frames >= n);
        if let Some((path, picture)) = shot {
            bench::save_capture(device, picture, path, self.config.format);
            eprintln!("saved {}, {fps:.0} fps", path.display());
            done = true;
        }
        if done {
            let mut took: Vec<f64> = s.took.iter().copied().collect();
            took.sort_by(f64::total_cmp);
            let usual = took.get(took.len() / 2).copied().unwrap_or(f64::NAN);
            let seconds = s.begun.elapsed().as_secs_f64();
            let share = s.sun.grade().share;
            eprintln!("star: {usual:.2} ms a frame, share {share}, {seconds:.0} s");
            if let Some(x) = s.extreme.as_ref().filter(|_| s.wanted) {
                eprintln!("extreme: {:?}", x.finish);
            }
            el.exit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_is_read_and_checked() {
        let mut p = Plan::default();
        for ok in [
            "star=3",
            "eye=1",
            "fly=1",
            "high=0.1",
            "tip=60",
            "grade=plain",
            "grade=extreme",
            "burst=6",
        ] {
            assert!(p.set(ok).is_some(), "{ok}");
        }
        assert_eq!((p.star, p.eye, p.fly), (2, true, true));
        for bad in ["star=0", "star=4", "eye", "grade=x", "high=x", "x=1"] {
            assert!(p.set(bad).is_none(), "{bad}");
        }
    }

    /// The flight has no jumps, never goes back, and ends low above the spots.
    #[test]
    fn the_flight_is_smooth() {
        let dt = 1.0 / 60.0;
        for star in [Star::sun(), Star::half(), Star::wolf_rayet()] {
            let mut last: Option<(Pose, [f64; 3])> = None;
            for k in 0..=(FLIGHT / dt) as usize {
                let p = flight(&star, k as f64 * dt);
                let Some((q, before)) = last else {
                    last = Some((p, [0.0; 3]));
                    continue;
                };
                let turn = near(p.round, q.round).angle_between(q.round);
                let rate = [
                    (p.high.ln() - q.high.ln()) / dt,
                    turn / dt,
                    (p.tip - q.tip) / dt,
                ];
                assert!(p.high <= q.high * 1.000_001, "goes back at {k}");
                assert!(rate[0].abs() < 2.4 && rate[1] < 0.35, "{rate:?} at {k}");
                if k > 1 {
                    let jump = (0..3).map(|i| (rate[i] - before[i]).abs());
                    assert!(jump.fold(0.0, f64::max) < 0.06, "{k}: {rate:?} {before:?}");
                }
                last = Some((p, rate));
            }
            let end = flight(&star, FLIGHT);
            assert!((end.high - Pose::edge(&star).high).abs() < 1e-9);
            assert!(end.high >= if star.wind { 0.9 } else { LOWEST });
        }
    }

    /// Pictures without a window, into the folder `COSMOS_SUN_PICTURES`: of the
    /// flight, every `COSMOS_SUN_EVERY` seconds, `COSMOS_SUN_LINES` high. Or all
    /// of them into the video `COSMOS_SUN_CLIP`, with ffmpeg. `COSMOS_SUN_SET`:
    /// as `--sun-set`. For looking at, and so that the whole way of a frame is
    /// tried.
    #[test]
    fn a_frame_without_a_window() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let folder = std::env::var_os("COSMOS_SUN_PICTURES");
        let number = |key: &str, or: f64| {
            let text = std::env::var(key).ok();
            text.map_or(or, |t| t.parse().expect("a number"))
        };
        let every = number("COSMOS_SUN_EVERY", FLIGHT);
        let (device, queue) = (&ctx.device, &ctx.queue);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut renderer = crate::render::Renderer::new(device, queue, format);
        let mut plan = Plan::default();
        if let Ok(set) = std::env::var("COSMOS_SUN_SET") {
            plan.set(&set).expect(Plan::USAGE);
        }
        let mut s = SunMode::new(device, queue, format, &plan);
        if std::env::var_os("COSMOS_SUN_CLIP").is_none() {
            // A clip shows it as the window does, where things come up softly.
            s.sun.wait(device, queue, &s.pipes);
        }
        let lines = number("COSMOS_SUN_LINES", 180.0) as u32;
        let size = (lines * 16 / 9, lines);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let mut clip = std::env::var_os("COSMOS_SUN_CLIP").map(|file| {
            use std::process::{Command, Stdio};
            let (wide, rate) = (format!("{}x{}", size.0, size.1), 1.0 / every);
            let from = ["-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &wide];
            let to = ["-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p"];
            let mut ffmpeg = Command::new("ffmpeg");
            ffmpeg.args(["-v", "error"]).args(from);
            ffmpeg.args(["-r", &format!("{rate:.3}"), "-i", "-"]);
            ffmpeg.args(to).args(["-movflags", "+faststart"]).arg(file);
            ffmpeg.stdin(Stdio::piped()).spawn().expect("ffmpeg")
        });
        let mut k = 0;
        while k as f64 * every <= FLIGHT {
            let second = k as f64 * every;
            k += 1;
            s.now = flight(&s.sun.star, second);
            s.minutes = 100.0 + second;
            let mut enc = device.create_command_encoder(&Default::default());
            s.encode((device, queue), &mut enc, &mut renderer, &view, size);
            let picture = bench::encode_capture(device, &mut enc, &texture);
            queue.submit([enc.finish()]);
            s.clock.after_submit();
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            s.clock.take();
            if let Some(clip) = &mut clip {
                let all = picture.buffer.slice(..);
                all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("poll");
                let data = all.get_mapped_range().expect("mapped");
                let to = clip.stdin.as_mut().expect("a pipe");
                for row in data.chunks(picture.row as usize) {
                    std::io::Write::write_all(to, &row[..size.0 as usize * 4]).expect("write");
                }
            } else if let Some(folder) = &folder {
                let path = std::path::Path::new(folder).join(format!("flight-{k:04}.png"));
                bench::save_capture(device, picture, &path, format);
            }
        }
        if let Some(mut clip) = clip {
            drop(clip.stdin.take());
            assert!(clip.wait().expect("ffmpeg").success());
        }
    }

    /// What is under the pointer follows it.
    #[test]
    fn a_drag_moves_the_ground_with_the_pointer() {
        let lines = 1000.0;
        let mut p = Pose {
            high: 0.1,
            ..Pose::home(&Star::sun())
        };
        // Straight down is the middle of the picture.
        let below = |p: &Pose| p.round * DVec3::Z;
        let spot = below(&p);
        p.drag(40.0, -25.0, lines);
        let (eye, right, up) = p.axes();
        let to = spot - eye;
        let z = to.dot(up.cross(right));
        let at = [to.dot(right), to.dot(up)].map(|x| x / z / TAN * 0.5 * lines);
        assert!(
            (at[0] - 40.0).abs() < 0.5 && (at[1] - 25.0).abs() < 0.5,
            "{at:?}"
        );
    }
}
