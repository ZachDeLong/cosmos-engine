//! The window: two worlds are chosen and aimed at each other while time waits, let go, and
//! watched. What the panels say is in [`crate::words`].

use crate::crash::Case;
use crate::keep;
use crate::live::{APART, Aim, Phase, Pull, Run, THETA};
use crate::stuff::Stuff;
use crate::words::{self, Ask};
use cosmos_gas::card::Card;
use cosmos_gas::film::save;
use cosmos_gas::gas::Quick;
use glam::{DVec3, Vec2};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

const TITLE: &str = "Cosmos Engine: two worlds collide (a trial)";
/// Units of time of a check without a window: a day and what comes before it.
const UNTIL: f64 = 112.0;

struct Args {
    pieces: usize,
    size: (u32, u32),
    full: bool,
    case: Case,
    stuff: Stuff,
    theta: f64,
    /// The pull leaf by leaf, each as long as it is good ([`Quick`]). A trial: only if asked for,
    /// or with more than a million pieces.
    quick: bool,
    /// Pictures a second to aim at, whatever the screen can show.
    fps: Option<f64>,
    /// A state to begin with, and how long after the touch it was.
    from: Option<String>,
    time: f64,
    bench: Option<String>,
    until: f64,
    shot: Option<String>,
    /// A picture without a window.
    still: Option<String>,
    after: f64,
    /// Let go at once.
    goes: bool,
    fast: f64,
}

fn args() -> Result<Args, String> {
    let mut own = Args {
        pieces: 100_000,
        size: (1600, 900),
        full: false,
        case: words::EXAMPLES[0].1,
        stuff: Stuff::Tables,
        theta: THETA,
        quick: false,
        fps: None,
        from: None,
        time: -3.0,
        bench: None,
        until: UNTIL,
        shot: None,
        still: None,
        after: 5.0,
        goes: false,
        fast: 1.0,
    };
    let mut all = std::env::args().skip(1);
    while let Some(name) = all.next() {
        match name.as_str() {
            "--full" => own.full = true,
            "--go" => own.goes = true,
            "--quick" => own.quick = true,
            "--old-rock" => own.stuff = Stuff::Tillotson,
            _ => {
                let value = all.next().ok_or(format!("{name} what?"))?;
                let number = || value.parse::<f64>().map_err(|_| format!("{name} {value}?"));
                match name.as_str() {
                    "--pieces" => own.pieces = number()?.clamp(5_000.0, 1e7) as usize,
                    "--case" => {
                        let k = number()?.clamp(1.0, words::EXAMPLES.len() as f64) as usize;
                        own.case = words::EXAMPLES[k - 1].1;
                    }
                    "--angle" => own.case.angle = number()?.clamp(0.0, 89.0),
                    "--speed" => own.case.speed = number()?.clamp(1.0, 6.0),
                    "--size" => {
                        let (w, h) = value.split_once('x').ok_or("--size 1600x900")?;
                        let one = |x: &str| x.parse::<u32>().map_err(|e| e.to_string());
                        own.size = (one(w)?.max(640), one(h)?.max(400));
                    }
                    "--theta" => own.theta = number()?.clamp(0.3, 1.0),
                    "--fps" => own.fps = Some(number()?.clamp(10.0, 500.0)),
                    "--from" => own.from = Some(value),
                    "--time" => own.time = number()?,
                    "--bench" => own.bench = Some(value),
                    "--until" => own.until = number()?,
                    "--shot" => own.shot = Some(value),
                    "--still" => own.still = Some(value),
                    "--after" => own.after = number()?,
                    "--fast" => own.fast = number()?.clamp(0.1, 8.0),
                    _ => return Err(format!("{name}? Known: --pieces N, --size WxH, --full")),
                }
            }
        }
    }
    own.quick |= own.pieces > 1_000_000;
    Ok(own)
}

/// So much a pull may be off because it is older than the step of its piece.
const OLD: f32 = 1e-3;

impl Args {
    fn pull(&self) -> Pull {
        if self.quick {
            Pull {
                theta: self.theta,
                quick: Some(Quick {
                    late: OLD,
                    ..Quick::default()
                }),
            }
        } else {
            self.theta.into()
        }
    }

    /// The worlds as asked for, and off if they are to go at once.
    fn run(&self, card: &Card, format: wgpu::TextureFormat) -> Result<Run, String> {
        let (many, stuff) = (self.pieces, self.stuff);
        let mut run = Run::new(card, &self.case, many, stuff, self.pull(), format);
        run.fast = self.fast;
        if let Some(fps) = self.fps {
            // With some time left for what is not the card's.
            run.pace.budget = 1e3 / fps - 0.3;
        }
        if let Some(path) = &self.from {
            let state = keep::load(path)?;
            if state.pieces.len() != run.first.0.pieces.len() {
                let n = state.pieces.len();
                return Err(format!("{path} is of {n} pieces: --pieces {n}"));
            }
            run.start_unrested(card, APART);
            run.go_on(card, &state, run.before + self.time);
        }
        Ok(run)
    }
}

/// What the hand holds.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Eye,
    /// The arrow, by a point that lies so far from its tip.
    Arrow(DVec3),
}

/// The mouse, and what it holds. It knows nothing of windows, so that a test can use it.
#[derive(Default)]
struct Hand {
    hold: Option<Hold>,
    mouse: (f64, f64),
}

impl Hand {
    fn at(&self) -> Vec2 {
        Vec2::new(self.mouse.0 as f32, self.mouse.1 as f32)
    }

    fn pulls(&self) -> bool {
        matches!(self.hold, Some(Hold::Arrow(_)))
    }

    fn press(&mut self, run: &Run, size: Vec2) {
        self.hold = Some(self.holds(run, size));
    }

    /// What a press at this place takes hold of.
    fn holds(&self, run: &Run, size: Vec2) -> Hold {
        if run.phase == Phase::Crash {
            return Hold::Eye;
        }
        let at = self.at();
        let view = run.eye.view();
        let from = run.stand()[1];
        let tip = from + run.aim.v * words::arrow(run);
        let near =
            |x: DVec3, reach: f32| view.on(x, size).is_some_and(|p| (p - at).length() < reach);
        let wide = view.wide(from, run.worlds.theia.radius, size);
        if (near(tip, 34.0) || near(from, wide.max(26.0)))
            && let Some(x) = view.plane(at, size)
        {
            let own = if near(tip, 34.0) {
                x - tip
            } else {
                DVec3::ZERO
            };
            return Hold::Arrow(own);
        }
        Hold::Eye
    }

    fn pull(&self, run: &mut Run, card: &Card, size: Vec2, off: DVec3) {
        let at = self.at();
        let Some(x) = run.eye.view().plane(at, size) else {
            return;
        };
        let v = (x - off - run.stand()[1]) / words::arrow(run);
        let aim = Aim::from(run.aim.x, v, &run.worlds);
        run.set_aim(card, aim.held(&run.worlds));
    }

    fn moved(&mut self, run: &mut Run, card: &Card, size: Vec2, x: f64, y: f64) {
        let from = self.mouse;
        self.mouse = (x, y);
        match self.hold {
            None => {}
            Some(Hold::Arrow(off)) => self.pull(run, card, size, off),
            Some(Hold::Eye) => {
                run.led = false;
                let eye = &mut run.eye;
                eye.round -= 0.25 * (x - from.0);
                eye.above = (eye.above + 0.25 * (y - from.1)).clamp(-88.0, 88.0);
            }
        }
    }
}

/// Does what the panels or a key ask for.
fn does(run: &mut Run, card: &Card, ask: Ask) {
    match ask {
        Ask::Go => run.let_go(),
        Ask::Stay => run.goes = false,
        Ask::Again => run.again(card),
        Ask::Case(k) => run.to(card, &words::EXAMPLES[k].1),
        Ask::Recipes(two) => run.recipes = two,
        Ask::Stuff(stuff) => run.stuff = stuff,
        Ask::Aim(angle, speed) => {
            let aim = Aim::at(angle, speed, &run.worlds);
            run.set_aim(card, aim);
        }
        Ask::Once(angle, speed) => {
            run.again(card);
            let aim = Aim::at(angle, speed, &run.worlds);
            run.set_aim(card, aim);
            run.let_go();
        }
        Ask::Pause => run.paused = !run.paused,
        Ask::Cut => {
            run.style.cut = !run.style.cut;
            run.led = true;
        }
        Ask::Fast(fast) => run.fast = fast,
        Ask::Lead => run.led = true,
    }
}

/// A place on the screens, as `COSMOS_WINDOW_AT` has it: x,y.
fn place(text: &str) -> Result<PhysicalPosition<i32>, String> {
    let (x, y) = text.split_once(',').ok_or("COSMOS_WINDOW_AT=x,y")?;
    let one = |s: &str| s.trim().parse::<i32>().map_err(|e| e.to_string());
    Ok(PhysicalPosition::new(one(x)?, one(y)?))
}

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    card: Card,
    run: Run,
    ui: egui::Context,
    ui_state: egui_winit::State,
    ui_draw: egui_wgpu::Renderer,
    last: Instant,
    began: Instant,
    /// Milliseconds between two pictures, a running mean.
    each: f64,
    panels: words::Panels,
    hand: Hand,
}

impl Gfx {
    fn new(el: &ActiveEventLoop, args: &Args) -> Result<Self, String> {
        // As in the viewer: for checks beside whoever uses the computer.
        let hidden = std::env::var_os("COSMOS_HIDDEN").is_some_and(|v| v == "1");
        let at = std::env::var("COSMOS_WINDOW_AT").ok();
        let at = at.map(|text| place(&text)).transpose()?;
        let mut own = Window::default_attributes()
            .with_title(TITLE)
            // A picture for a check takes the keyboard from nobody.
            .with_active(args.shot.is_none() && at.is_none() && !hidden)
            .with_visible(!hidden)
            .with_inner_size(PhysicalSize::new(args.size.0, args.size.1));
        if let Some(at) = at {
            own = own.with_position(at);
        }
        if args.full {
            own = own.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(el.create_window(own).map_err(|e| e.to_string())?);
        let instance = Card::instance();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let card = Card::open(instance, Some(&surface))?;
        let caps = surface.get_capabilities(&card.adapter);
        let srgb = caps.formats.iter().find(|f| f.is_srgb());
        let format = *srgb.or(caps.formats.first()).ok_or("no picture format")?;
        let inner = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | (caps.usages & wgpu::TextureUsages::COPY_SRC),
            format,
            width: inner.width.max(1),
            height: inner.height.max(1),
            present_mode: match args.fps {
                Some(_) => wgpu::PresentMode::AutoNoVsync,
                None => wgpu::PresentMode::AutoVsync,
            },
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&card.device, &config);
        let ui = egui::Context::default();
        ui.set_visuals(words::visuals());
        let ui_state = egui_winit::State::new(
            ui.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(card.device.limits().max_texture_dimension_2d as usize),
        );
        let ui_draw = egui_wgpu::Renderer::new(&card.device, format, Default::default());
        let mut run = args.run(&card, format)?;
        if args.goes {
            run.let_go();
        }
        Ok(Self {
            window,
            surface,
            config,
            card,
            run,
            ui,
            ui_state,
            ui_draw,
            last: Instant::now(),
            began: Instant::now(),
            each: 16.7,
            panels: words::Panels::default(),
            hand: Hand::default(),
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 {
            (self.config.width, self.config.height) = (size.width, size.height);
            self.surface.configure(&self.card.device, &self.config);
        }
    }

    fn size(&self) -> Vec2 {
        Vec2::new(self.config.width as f32, self.config.height as f32)
    }

    fn redraw(&mut self, el: &ActiveEventLoop, args: &Args) {
        use wgpu::CurrentSurfaceTexture::{Suboptimal, Success};
        let texture = match self.surface.get_current_texture() {
            Success(t) | Suboptimal(t) => t,
            _ => {
                self.surface.configure(&self.card.device, &self.config);
                std::thread::sleep(Duration::from_millis(10));
                return;
            }
        };
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64();
        self.last = now;
        self.each += (dt * 1e3 - self.each) * 0.05;
        let view = texture.texture.create_view(&Default::default());
        let raw = self.ui_state.take_egui_input(&self.window);
        let mut asks = vec![];
        let size = self.size();
        let (run, panels, each) = (&self.run, &mut self.panels, self.each);
        let (held, mouse) = (self.hand.pulls(), self.hand.at());
        let mut out = self.ui.run_ui(raw, |ui| {
            panels.show(ui.ctx(), run, size, mouse, held, each, &mut asks);
        });
        self.ui_state
            .handle_platform_output(&self.window, out.platform_output);
        let jobs = self.ui.tessellate(out.shapes, out.pixels_per_point);
        let (device, queue) = (self.card.device.clone(), self.card.queue.clone());
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in &deltas {
                self.ui_draw.update_texture(&device, &queue, id, delta);
            }
        }
        let size = (self.config.width, self.config.height);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };
        let shoot = args.shot.is_some() && self.began.elapsed().as_secs_f64() > args.after;
        let row = (size.0 * 4).next_multiple_of(256);
        let copy = shoot.then(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shot"),
                size: u64::from(row * size.1),
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let words = &mut self.ui_draw;
        self.run.frame(&self.card, dt, &view, size, |encoder| {
            words.update_buffers(&device, &queue, encoder, &jobs, &screen);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("words"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            words.render(&mut pass.forget_lifetime(), &jobs, &screen);
            if let Some(copy) = &copy {
                encoder.copy_texture_to_buffer(
                    texture.texture.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: copy,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row),
                            rows_per_image: None,
                        },
                    },
                    texture.texture.size(),
                );
            }
        });
        for id in out.textures_delta.free.drain() {
            self.ui_draw.free_texture(&id);
        }
        if let (Some(copy), Some(path)) = (copy, &args.shot) {
            let swap = matches!(
                self.config.format,
                wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm
            );
            let mut pixels = vec![];
            for line in self.card.read(&[&copy])[0].chunks(row as usize) {
                for p in line[..size.0 as usize * 4].as_chunks::<4>().0 {
                    let [a, b, c, _] = *p;
                    pixels.extend(if swap { [c, b, a, 255] } else { [a, b, c, 255] });
                }
            }
            match save(path, size, &pixels) {
                Ok(()) => println!("{path}, {:.0} pictures a second", 1e3 / self.each),
                Err(e) => eprintln!("{e}"),
            }
            el.exit();
        }
        self.window.pre_present_notify();
        queue.present(texture);
        for ask in asks {
            does(&mut self.run, &self.card, ask);
        }
    }

    fn asks(&mut self, ask: Ask) {
        does(&mut self.run, &self.card, ask);
    }

    fn key(&mut self, el: &ActiveEventLoop, key: &Key) {
        match key {
            Key::Named(NamedKey::Escape) => el.exit(),
            Key::Named(NamedKey::Space) => self.asks(Ask::Pause),
            Key::Named(NamedKey::Enter) => self.asks(Ask::Go),
            Key::Named(NamedKey::F11) => {
                let other = match self.window.fullscreen() {
                    Some(_) => None,
                    None => Some(Fullscreen::Borderless(None)),
                };
                self.window.set_fullscreen(other);
            }
            Key::Character(c) => match c.to_lowercase().as_str() {
                "r" => self.asks(Ask::Again),
                "x" => self.asks(Ask::Cut),
                "f" => self.asks(Ask::Lead),
                "h" => self.panels.hidden = !self.panels.hidden,
                "+" | "=" => self.asks(Ask::Fast((2.0 * self.run.fast).min(4.0))),
                "-" => self.asks(Ask::Fast((0.5 * self.run.fast).max(0.125))),
                k => {
                    if let Some(k) = k.parse::<usize>().ok().filter(|k| *k >= 1)
                        && k <= words::EXAMPLES.len()
                    {
                        self.asks(Ask::Case(k - 1));
                    }
                }
            },
            _ => {}
        }
    }

    fn input(&mut self, el: &ActiveEventLoop, event: &WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                self.key(el, &event.logical_key);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => self.hand.press(&self.run, self.size()),
            WindowEvent::MouseWheel { delta, .. } => {
                let by = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 50.0,
                };
                self.run.led = false;
                let eye = &mut self.run.eye;
                eye.far = (eye.far * 0.9f64.powf(by)).clamp(0.6, 90.0);
            }
            _ => {}
        }
    }
}

struct App {
    args: Args,
    gfx: Option<Gfx>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_none() {
            match Gfx::new(el, &self.args) {
                Ok(g) => self.gfx = Some(g),
                Err(e) => {
                    eprintln!("cosmos-crash needs a graphics card with Vulkan: {e}");
                    el.exit();
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(g) = &mut self.gfx else { return };
        let taken = g.ui_state.on_window_event(&g.window, &event).consumed;
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => g.resize(size),
            WindowEvent::RedrawRequested => g.redraw(el, &self.args),
            // A drag ends wherever it ends, and goes on over the panels.
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            } => g.hand.hold = None,
            WindowEvent::CursorMoved { position, .. } => {
                let size = g.size();
                g.hand
                    .moved(&mut g.run, &g.card, size, position.x, position.y);
            }
            _ if !taken => g.input(el, &event),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(g) = &self.gfx {
            g.window.request_redraw();
        }
    }
}

/// The same work without a window, 60 pictures a second at 2560 x 1440, and how long
/// each of them took.
fn bench(args: &Args, path: &str) -> Result<(), String> {
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
    let size = (2560, 1440);
    let card = Card::new()?;
    let began = Instant::now();
    let mut run = args.run(&card, FORMAT)?;
    println!(
        "{} pieces on {}, there after {:.1} s",
        run.first.0.pieces.len(),
        card.adapter.get_info().name,
        began.elapsed().as_secs_f64()
    );
    let to = card.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = to.create_view(&Default::default());
    let tick = Duration::from_secs_f64(1.0 / 60.0);
    let mut rows = String::from("time,real,ms,card,rounds,fast\n");
    // Those while the two are aimed come first, at a time below 0.
    let mut all: Vec<(f64, f64, f64)> = vec![];
    run.let_go();
    // A picture counts from its beginning until the card is done with it.
    run.pace.waits = true;
    let began = Instant::now();
    let (mut next, mut rested) = (began, None);
    while run.touched() < args.until && began.elapsed().as_secs_f64() < args.after.max(300.0) {
        let start = Instant::now();
        run.frame(&card, tick.as_secs_f64(), &view, size, |_| {});
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let real = began.elapsed().as_secs_f64();
        let time = if run.phase == Phase::Crash {
            if rested.is_none() {
                rested = Some(real);
                println!("at rest after {real:.1} s");
            }
            run.touched()
        } else {
            -99.0
        };
        rows += &format!(
            "{time:.3},{real:.3},{ms:.3},{:.3},{},{:.3}\n",
            run.pace.last.gas + run.pace.last.picture,
            run.pace.last.rounds,
            run.really
        );
        if all.len().is_multiple_of(600) {
            println!(
                "t {time:.1} after {real:.0} s: {:.2} ms a picture, {:.2} for {} rounds, {:.2} of the speed asked for",
                run.pace.last.picture,
                run.pace.last.gas,
                run.pace.last.rounds,
                run.really / run.fast
            );
        }
        all.push((time, ms, run.pace.last.gas + run.pace.last.picture));
        next += tick;
        match next.checked_duration_since(Instant::now()) {
            Some(rest) => std::thread::sleep(rest),
            None => next = Instant::now(),
        }
    }
    std::fs::write(path, rows).map_err(|e| e.to_string())?;
    let parts = [
        ("aimed", -100.0, -98.0),
        ("before the touch", -98.0, -0.3),
        ("to 1 h after", -0.3, 4.5),
        ("1 to 5 h", 4.5, 22.3),
        ("5 to 25 h", 22.3, 1e9),
        ("all of the crash", -98.0, 1e9),
    ];
    for (name, from, to) in parts {
        let own = |f: fn(&(f64, f64, f64)) -> f64| {
            let mut own: Vec<f64> = (all.iter())
                .filter(|a| (from..to).contains(&a.0))
                .map(f)
                .collect();
            own.sort_by(f64::total_cmp);
            own
        };
        for (what, own) in [("waited", own(|a| a.1)), ("card", own(|a| a.2))] {
            if own.is_empty() {
                continue;
            }
            let part = |p: f64| own[((own.len() - 1) as f64 * p) as usize];
            let late = own.iter().filter(|x| **x > 1e3 / 60.0).count();
            println!(
                "{name:>17}, {what:>6}: median {:5.1} ms, 99 of 100 below {:5.1}, longest {:5.1}; {late} of {} over 16.7",
                part(0.5),
                part(0.99),
                part(1.0),
                own.len()
            );
        }
    }
    println!(
        "{:.0} s for {:.0} units of time after the touch",
        began.elapsed().as_secs_f64(),
        run.touched()
    );
    if let Some(v) = &run.verdict {
        println!("{}", v.words);
    }
    Ok(())
}

/// The picture of the window with all its words after some seconds, without a window.
fn still(args: &Args, path: &str) -> Result<(), String> {
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
    let size = args.size;
    let card = Card::new()?;
    let mut run = args.run(&card, FORMAT)?;
    if args.goes {
        run.start_now(&card);
    }
    let to = card.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("still"),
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
    let ui = egui::Context::default();
    ui.set_visuals(words::visuals());
    let mut draw = egui_wgpu::Renderer::new(&card.device, FORMAT, Default::default());
    let mut panels = words::Panels::default();
    let row = (size.0 * 4).next_multiple_of(256);
    let copy = card.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("still"),
        size: u64::from(row * size.1),
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let all = (args.after * 60.0) as u32;
    for k in 0..=all {
        let across = egui::vec2(size.0 as f32, size.1 as f32);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, across)),
            time: Some(f64::from(k) / 60.0),
            ..Default::default()
        };
        let mut asks = vec![];
        let on = Vec2::new(size.0 as f32, size.1 as f32);
        let mut out = ui.run_ui(raw, |ui| {
            panels.show(ui.ctx(), &run, on, Vec2::ZERO, false, 16.7, &mut asks);
        });
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in &deltas {
                draw.update_texture(&card.device, &card.queue, id, delta);
            }
        }
        let jobs = ui.tessellate(out.shapes, out.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };
        let (device, queue) = (card.device.clone(), card.queue.clone());
        run.frame(&card, 1.0 / 60.0, &view, size, |encoder| {
            draw.update_buffers(&device, &queue, encoder, &jobs, &screen);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("words"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            draw.render(&mut pass.forget_lifetime(), &jobs, &screen);
            if k == all {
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
            }
        });
    }
    let mut pixels = vec![];
    for line in card.read(&[&copy])[0].chunks(row as usize) {
        for p in line[..size.0 as usize * 4].as_chunks::<4>().0 {
            pixels.extend([p[2], p[1], p[0], 255]);
        }
    }
    println!("{path}, touched {:.1} ago", run.touched());
    save(path, size, &pixels)
}

/// The program.
pub fn run() {
    let args = match args() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let done = match (&args.bench, &args.still) {
        (Some(path), _) => bench(&args, path),
        (_, Some(path)) => still(&args, path),
        _ => EventLoop::new()
            .and_then(|el| {
                el.set_control_flow(ControlFlow::Poll);
                el.run_app(&mut App { args, gfx: None })
            })
            .map_err(|e| e.to_string()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hand at the mouse, without a window: every step goes the way it goes in one.
    struct Player {
        card: Card,
        run: Run,
        hand: Hand,
        ui: egui::Context,
        panels: words::Panels,
        view: wgpu::TextureView,
        time: f64,
    }

    const SIZE: (u32, u32) = (1280, 720);

    impl Player {
        fn new() -> Self {
            const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
            let card = Card::new().expect("a graphics card");
            let case = &words::EXAMPLES[0].1;
            let run = Run::new(&card, case, 8_000, Stuff::Tables, 0.7, FORMAT);
            let to = card.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: SIZE.0,
                    height: SIZE.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            Self {
                view: to.create_view(&Default::default()),
                card,
                run,
                hand: Hand::default(),
                ui: egui::Context::default(),
                panels: words::Panels::default(),
                time: 0.0,
            }
        }

        fn size(&self) -> Vec2 {
            Vec2::new(SIZE.0 as f32, SIZE.1 as f32)
        }

        /// One picture with these events for the panels, and all words on the screen.
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
            self.time += 1.0 / 60.0;
            let across = egui::vec2(SIZE.0 as f32, SIZE.1 as f32);
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, across)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut asks = vec![];
            let (size, mouse, held) = (self.size(), self.hand.at(), self.hand.pulls());
            let (run, panels) = (&self.run, &mut self.panels);
            let mut out = self.ui.run_ui(raw, |ui| {
                panels.show(ui.ctx(), run, size, mouse, held, 16.7, &mut asks);
            });
            // Nobody draws the words here.
            out.textures_delta.clear();
            self.run
                .frame(&self.card, 1.0 / 60.0, &self.view, SIZE, |_| {});
            for ask in asks {
                does(&mut self.run, &self.card, ask);
            }
            let mut words = vec![];
            for shape in out.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    let on = text.galley.rect.translate(text.pos.to_vec2());
                    words.push((text.galley.text().to_string(), on));
                }
            }
            words
        }

        /// A press and a release on the words that begin so. Whether the panels had it.
        fn click(&mut self, name: &str) {
            self.frame(vec![]);
            let words = self.frame(vec![]);
            let on = words.iter().find(|w| w.0.starts_with(name));
            let pos = on.unwrap_or_else(|| panic!("no {name}")).1.center();
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            assert!(self.ui.egui_wants_pointer_input(), "{name} is not reached");
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }]);
            }
        }

        fn moved(&mut self, to: Vec2) {
            let size = self.size();
            let (x, y) = (f64::from(to.x), f64::from(to.y));
            self.hand.moved(&mut self.run, &self.card, size, x, y);
            let pos = egui::pos2(to.x, to.y);
            self.frame(vec![egui::Event::PointerMoved(pos)]);
        }

        fn tip(&self) -> Vec2 {
            let run = &self.run;
            let tip = run.stand()[1] + run.aim.v * words::arrow(run);
            run.eye.view().on(tip, self.size()).expect("on the screen")
        }
    }

    #[test]
    fn a_hand_aims_lets_go_and_throws_again() {
        let mut own = Player::new();
        for _ in 0..30 {
            own.frame(vec![]);
        }
        assert!(own.run.phase != Phase::Crash);

        // The tip of the arrow is free of panels, and follows the hand.
        let tip = own.tip();
        own.moved(tip);
        assert!(
            !own.ui.egui_wants_pointer_input(),
            "a panel hides the arrow"
        );
        let (size, before) = (own.size(), own.run.aim.v);
        own.hand.press(&own.run, size);
        assert!(own.hand.pulls());
        let to = tip + Vec2::new(-40.0, -50.0);
        for k in 1..=10 {
            own.moved(tip + (to - tip) * (k as f32 / 10.0));
        }
        own.hand.hold = None;
        let off = own.tip().distance(to);
        assert!(off < 6.0, "the tip is {off} beside the hand");
        assert!(own.run.aim.v.distance(before) > 0.02);

        // Beside the arrow the hand turns the view.
        own.moved(Vec2::new(640.0, 690.0));
        let round = own.run.eye.round;
        own.hand.press(&own.run, size);
        assert!(!own.hand.pulls());
        own.moved(Vec2::new(700.0, 690.0));
        own.hand.hold = None;
        assert!(own.run.eye.round != round);

        // The button lets go; the crash begins when the worlds are at rest.
        let aim = own.run.aim.v;
        own.click("Let go");
        assert!(own.run.goes);
        let mut pictures = 0;
        while own.run.phase != Phase::Crash {
            own.frame(vec![]);
            pictures += 1;
            assert!(pictures < 6000, "they do not come to rest");
        }
        let began = own.run.time;
        for _ in 0..60 {
            own.frame(vec![]);
        }
        assert!(own.run.time > began, "time stands still");

        // Pause holds the time, and once more brings both back to where they were aimed.
        does(&mut own.run, &own.card, Ask::Pause);
        own.frame(vec![]);
        let held = own.run.time;
        for _ in 0..10 {
            own.frame(vec![]);
        }
        assert_eq!(own.run.time, held);
        does(&mut own.run, &own.card, Ask::Again);
        assert!(own.run.phase != Phase::Crash);
        assert!(own.run.aim.v.distance(aim) < 1e-9, "the aim is lost");

        // Another example from the panel.
        own.click("Blown apart");
        for _ in 0..600 {
            own.frame(vec![]);
        }
        let mass = own.run.recipes[0].mass;
        assert!((mass - words::EXAMPLES[3].1.worlds[0].mass).abs() < 1e-9);
    }
}
