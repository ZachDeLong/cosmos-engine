//! A graphics card that is more than a second behind is late and not lost.
//!
//! Before the change in `third_party/wgpu-hal`, wgpu took the first picture that
//! came later than that for a lost device, and the viewer ended with "The device is
//! poisoned". Built-in graphics get there with work of their own, any card when
//! another program keeps it busy (research/notes/built-in-graphics-start.md).
//!
//! Opens a window and keeps the card busy for about 20 seconds, in pieces of a tenth
//! of a second, so it runs only when asked for:
//!
//! ```text
//! cargo test --release -p cosmos-viewer --test late_picture -- --ignored --nocapture
//! ```
//!
//! For the built-in graphics of a computer with two cards, set
//! `VK_LOADER_DRIVERS_SELECT='*amd*'`.
#![cfg(windows)]

#[path = "../src/window_at.rs"]
#[allow(dead_code)]
mod window_at;

use cubecl::future::block_on;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::window::{Window, WindowId};

const BUSY: &str = "
@group(0) @binding(0) var<storage, read_write> sum: atomic<u32>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    var x = f32(id.x) * 0.001;
    for (var k = 0u; k < 100000u; k++) { x = fract(x * 1.7 + 0.3); }
    atomicAdd(&sum, u32(x * 8.0));
}";

/// The work that follows every picture, and how long one piece of it may take.
const BEHIND: Duration = Duration::from_millis(1600);
const PIECE: Duration = Duration::from_millis(60);
const FRAMES: u32 = 12;

struct Card {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    /// Workgroups of a piece, and pieces after each picture.
    work: (u32, u32),
}

#[derive(Default)]
struct App {
    card: Option<Card>,
    frames: u32,
    shown: u32,
    late: u32,
    errors: Arc<Mutex<Vec<String>>>,
}

impl Card {
    fn new(el: &ActiveEventLoop, errors: &Arc<Mutex<Vec<String>>>) -> Self {
        let look = Window::default_attributes()
            .with_title("Cosmos Engine · late picture")
            .with_active(false);
        let window = Arc::new(window_at::create(el, look).expect("window"));
        let mut desc = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
            el.owned_display_handle(),
        ));
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let surface = instance.create_surface(window.clone()).expect("surface");
        let options = wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let adapter = block_on(instance.request_adapter(&options)).expect("a Vulkan card");
        eprintln!("{}", adapter.get_info().name);
        let (device, queue) =
            block_on(adapter.request_device(&Default::default())).expect("device");
        let said = errors.clone();
        device.set_device_lost_callback(move |why, text| {
            said.lock().unwrap().push(format!("lost, {why:?}: {text}"));
        });
        let said = errors.clone();
        device.on_uncaptured_error(Arc::new(move |e| said.lock().unwrap().push(e.to_string())));
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width, size.height)
            .expect("a surface for this card");
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(BUSY.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: None,
            compilation_options: Default::default(),
            cache: None,
        });
        let sum = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: sum.as_entire_binding(),
            }],
        });
        let mut card = Self {
            window,
            surface,
            config,
            device,
            queue,
            pipeline,
            bind,
            work: (1, 1),
        };
        // As much as this card does in the time of a piece.
        loop {
            let from = Instant::now();
            card.busy();
            let _ = card.device.poll(wgpu::PollType::wait_indefinitely());
            let took = from.elapsed();
            if took >= PIECE || card.work.0 >= 32_768 {
                card.work.1 = (BEHIND.as_secs_f64() / took.as_secs_f64()).ceil() as u32;
                eprintln!("{} pieces of {took:.0?} after each picture", card.work.1);
                return card;
            }
            card.work.0 *= 2;
        }
    }

    fn busy(&self) {
        for _ in 0..self.work.1 {
            let mut enc = self.device.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind, &[]);
                pass.dispatch_workgroups(self.work.0, 1, 1);
            }
            self.queue.submit([enc.finish()]);
        }
    }

    fn show(&self, picture: wgpu::SurfaceTexture) {
        let view = picture.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        self.queue.submit([enc.finish()]);
        self.queue.present(picture);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.card.is_none() {
            self.card = Some(Card::new(el, &self.errors));
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(card) = &mut self.card else { return };
        if let WindowEvent::Resized(size) = event {
            (card.config.width, card.config.height) = (size.width.max(1), size.height.max(1));
            card.surface.configure(&card.device, &card.config);
        }
        if event != WindowEvent::RedrawRequested {
            return;
        }
        let from = Instant::now();
        let got = card.surface.get_current_texture();
        let took = from.elapsed();
        match got {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                self.shown += 1;
                eprintln!("a picture after {took:.0?}");
                card.show(t);
                card.busy();
            }
            wgpu::CurrentSurfaceTexture::Timeout => self.late += 1,
            other => eprintln!("{other:?} after {took:.0?}"),
        }
        self.frames += 1;
        if self.frames == FRAMES || !self.errors.lock().unwrap().is_empty() {
            el.exit();
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(card) = &self.card {
            card.window.request_redraw();
        }
    }
}

#[test]
#[ignore = "opens a window and keeps the graphics card busy for 20 seconds"]
fn a_picture_that_comes_late_loses_no_card() {
    let el = EventLoop::builder().with_any_thread(true).build();
    let el = el.expect("event loop");
    el.set_control_flow(ControlFlow::Poll);
    let mut app = App::default();
    el.run_app(&mut app).expect("run");
    let (shown, late) = (app.shown, app.late);
    eprintln!("{shown} pictures, {late} times none after a second");
    let errors = app.errors.lock().unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(shown >= FRAMES / 3, "{shown} pictures of {FRAMES}");
    if late == 0 {
        eprintln!("NOTE: this card never let a picture wait, so the change was not tried");
    }
}
