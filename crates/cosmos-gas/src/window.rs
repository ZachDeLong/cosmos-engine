//! The window of a trial: a simulation that is played in it, a few panels, and checks
//! without a window. The torn star and the planet both use it.

use crate::card::Card;
use crate::film::save;
use egui::{Align2, Color32, RichText};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

/// What a trial shows and how it is steered.
pub trait Play: Sized {
    /// Of the window.
    const TITLE: &'static str;
    /// The program, for messages.
    const NAME: &'static str;
    /// Pieces to begin with, and the last moment of a check without a window.
    const PIECES: usize;
    const UNTIL: f64;

    fn new(card: &Card, pieces: usize, out: wgpu::TextureFormat) -> Self;
    /// One picture, `dt` seconds after the last one. `then` may add to it.
    fn frame(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    );
    fn again(&mut self, card: &Card);
    /// With or without gas, from the beginning.
    fn other(&mut self, card: &Card);
    /// Another case, if there is one: the P key and a button with these words.
    fn next(&mut self, _: &Card) {}
    fn next_name(&self) -> Option<&'static str> {
        None
    }
    fn paused(&mut self) -> &mut bool;
    /// How many times faster than normal the clock is to run.
    fn fast(&mut self, fast: f64);
    fn is_fast(&self) -> f64;
    fn drag(&mut self, x: f64, y: f64);
    fn wheel(&mut self, by: f64);
    /// The words at the top: a title, then lines; the first of them is pale.
    fn title(&self) -> (String, Vec<String>);
    /// What the button for the other way says.
    fn button(&self) -> &'static str;
    /// A key that only this trial has: whether it took it.
    fn key(&mut self, _: &Card, _: &str) -> bool {
        false
    }
    /// The words about the keys, if they are other ones than usual.
    fn keys(&self) -> Option<&'static str> {
        None
    }
    /// The words at the bottom: what is real, what is made up.
    fn honest(&self) -> [&'static str; 2];
    fn now(&self) -> Now;
    /// Whether a picture comes back only when the card is done with it. For checks.
    fn waits(&mut self, _: bool) {}
    /// More columns for the table of a check: their names, and what is in them now.
    fn row(&self) -> (&'static str, String) {
        ("", String::new())
    }
}

/// How a run goes, for checks.
pub struct Now {
    pub pieces: u32,
    pub time: f64,
    /// Milliseconds the card worked on the last picture; for a round, a sort, a picture.
    pub worked: f64,
    pub cost: [f64; 3],
    pub rounds: u32,
    pub really: f64,
}

struct Args {
    pieces: usize,
    size: (u32, u32),
    full: bool,
    bench: Option<String>,
    until: f64,
    shot: Option<String>,
    after: f64,
    fast: f64,
}

fn args<P: Play>() -> Result<Args, String> {
    let mut own = Args {
        pieces: P::PIECES,
        size: (1600, 900),
        full: false,
        bench: None,
        until: P::UNTIL,
        shot: None,
        after: 5.0,
        fast: 1.0,
    };
    let mut all = std::env::args().skip(1);
    while let Some(name) = all.next() {
        // For the program itself.
        let theirs = ["--case=", "--theta=", "--budget="];
        if name == "--heavy" || theirs.iter().any(|o| name.starts_with(o)) {
            continue;
        }
        if name == "--full" {
            own.full = true;
            continue;
        }
        let value = all.next().ok_or(format!("{name} what?"))?;
        let number = || value.parse::<f64>().map_err(|_| format!("{name} {value}?"));
        match name.as_str() {
            "--pieces" => own.pieces = number()?.clamp(2_000.0, 2e6) as usize,
            "--size" => {
                let (w, h) = value.split_once('x').ok_or("--size 1600x900")?;
                let one = |x: &str| x.parse::<u32>().map_err(|e| e.to_string());
                own.size = (one(w)?.max(320), one(h)?.max(200));
            }
            "--bench" => own.bench = Some(value),
            "--until" => own.until = number()?,
            "--shot" => own.shot = Some(value),
            "--after" => own.after = number()?,
            "--fast" => own.fast = number()?.clamp(0.1, 8.0),
            _ => return Err(format!("{name}? Known: --pieces N, --size WxH, --full")),
        }
    }
    Ok(own)
}

struct Gfx<P> {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    card: Card,
    show: P,
    ui: egui::Context,
    ui_state: egui_winit::State,
    ui_draw: egui_wgpu::Renderer,
    last: Instant,
    began: Instant,
    /// Milliseconds between two pictures, a running mean.
    each: f64,
    panels: bool,
    drag: Option<(f64, f64)>,
    mouse: (f64, f64),
}

struct App<P> {
    args: Args,
    gfx: Option<Gfx<P>>,
}

fn panels<P: Play>(ctx: &egui::Context, show: &mut P, each: f64, act: &mut Act) {
    let frame = egui::Frame::NONE
        .fill(Color32::from_black_alpha(150))
        .corner_radius(6)
        .inner_margin(12);
    let dim = Color32::from_gray(165);
    egui::Area::new(egui::Id::unique("top"))
        .anchor(Align2::LEFT_TOP, [14.0, 14.0])
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_max_width(330.0);
                let (title, lines) = show.title();
                ui.label(RichText::new(title).size(17.0).color(Color32::WHITE));
                for (k, line) in lines.iter().enumerate() {
                    if k == 0 {
                        ui.label(RichText::new(line).color(dim));
                        ui.add_space(4.0);
                    } else {
                        ui.label(line);
                    }
                }
                ui.label(RichText::new(format!("{:.0} pictures a second", 1e3 / each)).color(dim));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let paused = show.paused();
                    if ui.button(if *paused { "Go on" } else { "Pause" }).clicked() {
                        *paused = !*paused;
                    }
                    if ui.button("Again").clicked() {
                        act.again = true;
                    }
                    if ui.button(show.button()).clicked() {
                        act.other = true;
                    }
                });
                if let Some(name) = show.next_name()
                    && ui.button(name).clicked()
                {
                    act.next = true;
                }
                ui.horizontal(|ui| {
                    for (fast, name) in [(0.25, "¼×"), (1.0, "1×"), (2.0, "2×"), (4.0, "4×")] {
                        if ui.selectable_label(show.is_fast() == fast, name).clicked() {
                            show.fast(fast);
                        }
                    }
                });
            });
        });
    egui::Area::new(egui::Id::unique("bottom"))
        .anchor(Align2::LEFT_BOTTOM, [14.0, -14.0])
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_max_width(620.0);
                let [real, made_up] = show.honest();
                ui.label(RichText::new(real).color(Color32::from_gray(215)));
                ui.label(RichText::new(made_up).color(dim));
                let more = show.next_name().map_or("", |_| "P: next · ");
                let keys = "Drag: turn · wheel: nearer, farther · Space: pause · R: again · G: with or without \
                            gas · 1 2 3 4: speed · H: hide this · F11: whole screen · Esc: end";
                let keys = match show.keys() {
                    Some(own) => own.to_owned(),
                    None => format!("{more}{keys}"),
                };
                ui.label(RichText::new(keys).color(dim));
            });
        });
}

/// What was asked for in the panels.
#[derive(Default)]
struct Act {
    next: bool,
    again: bool,
    other: bool,
}

impl<P: Play> Gfx<P> {
    fn new(el: &ActiveEventLoop, args: &Args) -> Result<Self, String> {
        let mut own = Window::default_attributes()
            .with_title(P::TITLE)
            // A picture for a check takes the keyboard from nobody.
            .with_active(args.shot.is_none())
            .with_inner_size(PhysicalSize::new(args.size.0, args.size.1));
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
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&card.device, &config);
        let ui = egui::Context::default();
        ui.set_visuals(egui::Visuals::dark());
        let ui_state = egui_winit::State::new(
            ui.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(card.device.limits().max_texture_dimension_2d as usize),
        );
        let ui_draw = egui_wgpu::Renderer::new(&card.device, format, Default::default());
        let mut show = P::new(&card, args.pieces, format);
        show.fast(args.fast);
        Ok(Self {
            window,
            surface,
            config,
            card,
            show,
            ui,
            ui_state,
            ui_draw,
            last: Instant::now(),
            began: Instant::now(),
            each: 16.7,
            panels: true,
            drag: None,
            mouse: (0.0, 0.0),
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 {
            (self.config.width, self.config.height) = (size.width, size.height);
            self.surface.configure(&self.card.device, &self.config);
        }
    }

    fn other(&mut self) {
        self.show.other(&self.card);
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
        let mut act = Act::default();
        let (show, each, on) = (&mut self.show, self.each, self.panels);
        let mut out = self.ui.run_ui(raw, |ui| {
            if on {
                panels(ui.ctx(), show, each, &mut act);
            }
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
        self.show.frame(&self.card, dt, &view, size, |encoder| {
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
        if act.again {
            self.show.again(&self.card);
        }
        if act.other {
            self.other();
        }
        if act.next {
            self.show.next(&self.card);
        }
    }

    fn key(&mut self, el: &ActiveEventLoop, key: &Key) {
        let s = &mut self.show;
        if let Key::Character(c) = key
            && s.key(&self.card, &c.to_lowercase())
        {
            return;
        }
        match key {
            Key::Named(NamedKey::Escape) => el.exit(),
            Key::Named(NamedKey::Space) => {
                let paused = s.paused();
                *paused = !*paused;
            }
            Key::Named(NamedKey::F11) => {
                let other = match self.window.fullscreen() {
                    Some(_) => None,
                    None => Some(Fullscreen::Borderless(None)),
                };
                self.window.set_fullscreen(other);
            }
            Key::Character(c) => match c.to_lowercase().as_str() {
                "r" => s.again(&self.card),
                "g" => self.other(),
                "p" => s.next(&self.card),
                "h" => self.panels = !self.panels,
                "1" => s.fast(0.25),
                "2" => s.fast(1.0),
                "3" => s.fast(2.0),
                "4" => s.fast(4.0),
                _ => {}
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
                state,
                button: MouseButton::Left,
                ..
            } => self.drag = (*state == ElementState::Pressed).then_some(self.mouse),
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x, position.y);
                if let Some(from) = self.drag {
                    self.show.drag(position.x - from.0, position.y - from.1);
                    self.drag = Some(self.mouse);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let by = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 50.0,
                };
                self.show.wheel(by);
            }
            _ => {}
        }
    }
}

impl<P: Play> ApplicationHandler for App<P> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_none() {
            match Gfx::new(el, &self.args) {
                Ok(g) => self.gfx = Some(g),
                Err(e) => {
                    eprintln!("{} needs a graphics card with Vulkan: {e}", P::NAME);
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
            // A drag ends wherever it ends.
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            } => g.drag = None,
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
fn bench<P: Play>(args: &Args, path: &str) -> Result<(), String> {
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
    let size = (2560, 1440);
    let card = Card::new()?;
    let began = Instant::now();
    let mut show = P::new(&card, args.pieces, FORMAT);
    show.fast(args.fast);
    show.waits(true);
    println!(
        "{} pieces on {}, ready after {:.1} s",
        show.now().pieces,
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
    let mut rows = format!("time,real,ms,card,picture,rounds,fast{}\n", show.row().0);
    let (mut all, mut at, mut late, mut card_ms) = (vec![], vec![], 0u32, vec![]);
    let began = Instant::now();
    let mut next = began;
    while show.now().time < args.until && began.elapsed().as_secs_f64() < args.after.max(240.0) {
        let start = Instant::now();
        show.frame(&card, tick.as_secs_f64(), &view, size, |_| {});
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let real = began.elapsed().as_secs_f64();
        let now = show.now();
        rows += &format!(
            "{:.3},{real:.3},{ms:.3},{:.3},{:.3},{},{:.3}{}\n",
            now.time,
            now.worked,
            now.cost[2],
            now.rounds,
            now.really,
            show.row().1
        );
        if all.len() % 600 == 0 {
            println!(
                "t {:.1} after {real:.0} s: {:.2} ms a round, {:.2} a sort, {:.2} a picture, {} rounds, {:.2} times life",
                now.time, now.cost[0], now.cost[1], now.cost[2], now.rounds, now.really
            );
        }
        all.push(ms);
        card_ms.push(now.worked);
        at.push(now.time);
        late += u32::from(ms > 1e3 / 60.0);
        next += tick;
        match next.checked_duration_since(Instant::now()) {
            Some(rest) => std::thread::sleep(rest),
            None => next = Instant::now(),
        }
    }
    std::fs::write(path, rows).map_err(|e| e.to_string())?;
    let report = |name: &str, own: &mut Vec<f64>| {
        own.sort_by(f64::total_cmp);
        let part = |p: f64| own[((own.len() - 1) as f64 * p) as usize];
        println!(
            "{name}: median {:.1} ms, 95 of 100 below {:.1}, 99 below {:.1}, longest {:.1}",
            part(0.5),
            part(0.95),
            part(0.99),
            part(1.0)
        );
    };
    for (what, list) in [("waited for", &all), ("the card's own time", &card_ms)] {
        println!("{what}:");
        for k in 0..7 {
            let part = args.until / 6.0;
            let (from, to) = (f64::from(k) * part, f64::from(k + 1) * part);
            let own = list.iter().zip(&at);
            let mut own: Vec<f64> = own
                .filter(|(_, t)| k == 6 || (from..to).contains(*t))
                .map(|(ms, _)| *ms)
                .collect();
            if !own.is_empty() {
                let name = format!("{from:4.0} to {to:4.0}");
                report(if k == 6 { "all" } else { &name }, &mut own);
            }
        }
    }
    println!(
        "{late} of {} pictures over 16.7 ms; {:.0} s for {:.0} units of time",
        all.len(),
        began.elapsed().as_secs_f64(),
        show.now().time
    );
    Ok(())
}

/// The program.
pub fn run<P: Play>() {
    let args = match args::<P>() {
        Ok(args) => args,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let done = match &args.bench {
        Some(path) => bench::<P>(&args, path),
        None => EventLoop::new()
            .and_then(|el| {
                el.set_control_flow(ControlFlow::Poll);
                el.run_app(&mut App::<P> { args, gfx: None })
            })
            .map_err(|e| e.to_string()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
