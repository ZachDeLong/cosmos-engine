//! While the window's first place is made on other threads, it shows that something
//! happens. The driver needs one to two seconds for the pipelines the first time a
//! program runs, and a third of a second later on.

use crate::frame_log::{self, At, What};
use cosmos_gpu::context::GpuContext;
use cosmos_gpu::loading::spawn_as;
use std::time::Instant;

/// The name of the thread that makes the first place. Without that there is no program, so
/// a panic there is shown like one of the window ([`crate::fatal::show_panics`]).
const THREAD: &str = "opening";

/// The dark between the stars.
const DARK: wgpu::Color = wgpu::Color {
    r: 0.0012,
    g: 0.0015,
    b: 0.0025,
    a: 1.0,
};
/// Whoever is quicker than this needs no words, in seconds since there is a window.
const QUICK: f64 = 0.4;

pub struct Curtain<'a> {
    pub window: &'a winit::window::Window,
    pub surface: &'a wgpu::Surface<'static>,
    pub ctx: &'a GpuContext,
    pub config: &'a wgpu::SurfaceConfiguration,
    pub egui: &'a egui::Context,
    pub painter: &'a mut egui_wgpu::Renderer,
    /// Nobody looks at a window that a script plays in.
    pub shows: bool,
    /// When the window was made.
    pub since: Instant,
}

impl Curtain<'_> {
    /// Do `work` on another thread and draw meanwhile.
    pub fn during<T: Send + 'static>(&mut self, work: impl FnOnce() -> T + Send + 'static) -> T {
        if !self.shows {
            return work();
        }
        let thread = spawn_as(THREAD, work);
        while !thread.is_finished() {
            crate::turns::still_here();
            self.draw();
        }
        let done = thread.join();
        done.unwrap_or_else(|e| std::panic::resume_unwind(e))
    }

    fn draw(&mut self) {
        frame_log::frame(0);
        frame_log::note(What::Loading);
        frame_log::now(At::Screen);
        let Some(tex) = crate::picture(self.surface, self.ctx, self.config) else {
            return std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let view = tex.texture.create_view(&Default::default());
        let size = [self.config.width, self.config.height];
        let points = self.window.scale_factor() as f32;
        let time = self.since.elapsed().as_secs_f64();
        let mut out = self.egui.run_ui(input(size, points, time), |ui| {
            if time > QUICK {
                turning(ui.ctx(), time);
            }
        });
        let jobs = self.egui.tessellate(out.shapes, out.pixels_per_point);
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in &deltas {
                self.painter.update_texture(device, queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: out.pixels_per_point,
        };
        let mut enc = device.create_command_encoder(&Default::default());
        self.painter
            .update_buffers(device, queue, &mut enc, &jobs, &screen);
        let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("curtain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(DARK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.painter
            .render(&mut pass.forget_lifetime(), &jobs, &screen);
        frame_log::now(At::Submit);
        queue.submit([enc.finish()]);
        for id in out.textures_delta.free.drain() {
            self.painter.free_texture(&id);
        }
        frame_log::now(At::Present);
        self.window.pre_present_notify();
        queue.present(tex);
        frame_log::shown();
        let _ = device.poll(wgpu::PollType::Poll);
        frame_log::now(At::Loads);
        // Not hundreds of times a second: the threads need the processor.
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
}

/// What egui hears of a window of this size, on a screen with so many pixels to a point.
/// It has to come as the screen's own: `set_pixels_per_point` would be kept as a zoom, and
/// the window's frames after this one would have the screen's on top of it.
fn input(size: [u32; 2], points: f32, time: f64) -> egui::RawInput {
    let screen = egui::vec2(size[0] as f32, size[1] as f32) / points;
    let mut raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
        time: Some(time),
        ..Default::default()
    };
    let screen = raw.viewports.entry(raw.viewport_id).or_default();
    screen.native_pixels_per_point = Some(points);
    raw
}

/// A moon goes round a planet.
fn turning(ctx: &egui::Context, time: f64) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let mid = ctx.content_rect().center();
    let (sin, cos) = (1.6 * time).sin_cos();
    let at = |r: f32| mid + egui::vec2(r * cos as f32, 0.35 * r * sin as f32);
    let track = egui::Stroke::new(1.0, egui::Color32::from_gray(48));
    painter.add(egui::Shape::ellipse_stroke(
        mid,
        egui::vec2(46.0, 0.35 * 46.0),
        track,
    ));
    let moon = |on| {
        if on {
            painter.circle_filled(at(46.0), 4.0, egui::Color32::from_gray(205));
        }
    };
    moon(sin < 0.0);
    painter.circle_filled(mid, 15.0, egui::Color32::from_rgb(150, 132, 104));
    moon(sin >= 0.0);
    painter.text(
        mid + egui::vec2(0.0, crate::window_at::BELOW),
        egui::Align2::CENTER_CENTER,
        crate::window_at::WORDS,
        egui::FontId::proportional(crate::window_at::SIZE),
        egui::Color32::from_gray(crate::window_at::GREY),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The packaged program vanished without a word if something failed while it opened.
    #[test]
    fn a_failure_while_it_opens_is_shown() {
        let name = || std::thread::current().name().map(String::from);
        let opening = spawn_as(THREAD, name).join().unwrap();
        assert!(!crate::fatal::goes_on(opening.as_deref()));
        // Of a ring that is loaded later the window says so itself.
        let later = cosmos_gpu::loading::spawn(name).join().unwrap();
        assert!(crate::fatal::goes_on(later.as_deref()));
        assert!(!crate::fatal::goes_on(None));
    }

    /// The words are as large after it as if it had not been there.
    #[test]
    fn the_scale_of_the_screen_counts_once() {
        let ctx = egui::Context::default();
        let (size, points) = ([1600, 960], 1.5);
        let mut wide = 0.0;
        for time in [0.0, 0.5, 1.0] {
            let out = ctx.run_ui(input(size, points, time), |ui| {
                turning(ui.ctx(), time);
                wide = ui.ctx().content_rect().width();
            });
            assert_eq!(out.pixels_per_point, points);
        }
        assert!((wide - 1600.0 / 1.5).abs() < 0.1, "{wide}");
        // The window's own first frame, as egui-winit tells of it.
        let mut raw = egui::RawInput::default();
        let screen = raw.viewports.entry(raw.viewport_id).or_default();
        screen.native_pixels_per_point = Some(points);
        let out = ctx.run_ui(raw, |_| {});
        assert_eq!((out.pixels_per_point, ctx.zoom_factor()), (points, 1.0));
    }
}
