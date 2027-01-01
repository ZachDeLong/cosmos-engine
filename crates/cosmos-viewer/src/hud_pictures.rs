//! What the window shows of the ring at the size of a small laptop, without a
//! window: `cargo test -p cosmos-viewer --release pictures_of_the_panels --
//! --ignored`, with the folder in `COSMOS_PICTURES`, and the pixels of a point in
//! `COSMOS_SCALE`, such as 1.5 for a screen at 150%.

use super::*;
use crate::camera::Camera;
use crate::render::thrown::{self, Own};
use crate::render::{FrameUniform, Renderer, RingSource};
use crate::{MOON_DISC, PLANET_DISC, SPRITE_LIGHT, bench, clip, patch_draw};
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::disc_radius;
use cosmos_gpu::render::SharedAllocation;
use cosmos_reference::moons;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const SIZE: (u32, u32) = (1280, 720);

struct Studio<'a> {
    gpu: &'a GpuContext,
    egui: egui::Context,
    words: egui_wgpu::Renderer,
    ring: Renderer,
    folder: std::path::PathBuf,
    frames: u32,
    scale: f32,
    /// Without a file: to wait for something.
    dry: bool,
    /// Where a hand holds a moon that is not in the run yet, and how heavy it is.
    hand: Option<([f64; 2], f64)>,
    /// The moon with a line around it.
    line: crate::render::thrown::Line,
}

impl Studio<'_> {
    /// Frames of the panels, a click on the text that begins with `name` if there is
    /// one, and then the picture.
    fn picture(&mut self, c: &mut Clock, d: &mut Display, camera: &Camera, name: Option<&str>) {
        let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
        let (view, right, up) = camera.matrices(w / h);
        let moons = c.sim().shown_moons(c.tau());
        let mut frame = |events: Vec<egui::Event>| {
            self.frames += 1;
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w, h) / self.scale,
                )),
                time: Some(f64::from(self.frames) / 60.0),
                events,
                ..Default::default()
            };
            let window = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
            window.native_pixels_per_point = Some(self.scale);
            let mut out = self.egui.run_ui(raw, |x| {
                if let Some(g) = &d.guide {
                    g.paint(x.ctx(), &moons, view, (w, h), None);
                }
                ui(x.ctx(), c, d, &Stats::default());
            });
            for (id, all) in out.textures_delta.set.drain() {
                for new in &all {
                    let (device, queue) = (&self.gpu.device, &self.gpu.queue);
                    self.words.update_texture(device, queue, id, new);
                }
            }
            out
        };
        let mut out = frame(vec![]);
        (0..30).for_each(|_| out = frame(vec![]));
        if let Some(name) = name {
            let text = |s: &egui::epaint::ClippedShape| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with(name) => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            };
            let pos = out.shapes.iter().find_map(text).expect("the text");
            for pressed in [true, false] {
                let button = egui::PointerButton::Primary;
                let modifiers = Default::default();
                let press = egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                };
                frame(vec![egui::Event::PointerMoved(pos), press]);
            }
            (0..30).for_each(|_| out = frame(vec![]));
        }

        let gpu = self.gpu;
        let to = patch_draw::make_texture(&gpu.device, "picture", SIZE, 1, FORMAT);
        let picture = to.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let disc = |m: &Moon| {
            let at = [m.r.x as f32, m.r.y as f32, m.r.z as f32];
            (at, disc_radius(MOON_DISC, m.gm), [0.78, 0.78, 0.80])
        };
        let planet = ([0.0; 3], PLANET_DISC, [0.50, 0.46, 0.41]);
        let discs: Vec<_> = std::iter::once(planet)
            .chain(moons.iter().map(disc))
            .chain(self.hand.map(|([x, y], gm)| {
                let at = [x as f32, y as f32, 0.0];
                (at, disc_radius(MOON_DISC, gm), [0.78, 0.78, 0.80])
            }))
            .collect();
        self.ring.set_discs(&gpu.queue, &discs);
        let mut own: Vec<_> = moons.iter().map(Own::of).collect();
        own.extend(self.hand.map(|([x, y], gm)| Own {
            // The first that is thrown.
            id: 1,
            at: glam::DVec3::new(x, y, 0.0),
            radius: moons::disc_radius(gm),
            face: moons::disc_radius(gm),
        }));
        let speeds = thrown::speeds(&own, &moons);
        let time = c.sim().time() + c.tau();
        self.ring.set_flows(&gpu.queue, &speeds, time);
        self.ring.line = self.line;
        self.ring.set_moons(&own, &[]);
        (self.ring.theme, self.ring.tint, self.ring.turn) = (d.theme, d.tint, camera.turn);
        let s = c.sim().sprites(&gpu.client, c.tau());
        let frame = FrameUniform {
            view_proj: view,
            right,
            up,
            viewport: [w, h],
            sprite_px: d.sprite_px,
            tau: s.as_ref().map_or(c.tau(), |s| s.tau) as f32,
            intensity: d.intensity,
            color_mode: 0.0,
            color_gain: d.color_gain,
            exposure: d.exposure,
            line: [0.45, 0.55, 0.75, 0.35],
            light: d.intensity * SPRITE_LIGHT,
        };
        let sim = c.sim();
        let handles = s.map_or_else(
            || [sim.out_pos.clone(), sim.out_vel.clone()],
            |s| [s.pos, s.vel],
        );
        let shared = handles.map(|h| SharedAllocation::of_handle(gpu, &h));
        let bytes = sim.n as u64 * 16;
        let ring = RingSource::Sprites(shared.each_ref().map(|s| s.binding(bytes)), sim.n as u32);
        let (device, queue) = (&gpu.device, &gpu.queue);
        self.ring
            .encode(device, queue, &mut enc, &picture, SIZE, &frame, ring, false);
        let load = wgpu::LoadOp::Load;
        let on = (&picture, SIZE);
        clip::paint(
            &self.egui,
            &mut self.words,
            out,
            (device, queue, &mut enc),
            on,
            load,
        );
        let shot = bench::encode_capture(device, &mut enc, &to);
        queue.submit([enc.finish()]);
        if self.dry {
            return;
        }
        let file = self.folder.join(format!("{}.png", self.frames));
        bench::save_capture(device, shot, &file, FORMAT);
        println!("{}", file.display());
    }
}

fn studio(gpu: &GpuContext) -> Studio<'_> {
    let folder = std::env::var_os("COSMOS_PICTURES").expect("COSMOS_PICTURES");
    let egui = egui::Context::default();
    style(&egui);
    Studio {
        gpu,
        egui,
        words: egui_wgpu::Renderer::new(&gpu.device, FORMAT, Default::default()),
        ring: Renderer::new(&gpu.device, &gpu.queue, FORMAT),
        folder: folder.into(),
        frames: 0,
        dry: false,
        hand: None,
        line: None,
        scale: std::env::var("COSMOS_SCALE").map_or(1.0, |s| s.parse().expect("a scale")),
    }
}

#[test]
#[ignore = "writes pictures"]
fn pictures_of_the_panels() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut s = studio(gpu);
    let mut c = Clock::new(gpu, 1_000_000, crate::SEED, None, None, 0).unwrap();
    assert!(c.want_solid(gpu, true));
    let mut camera = Camera::new();
    camera.goal.distance = 2.6;
    camera.now = camera.goal;
    let mut d = Display {
        details: false,
        show_hud: false,
        show_guides: false,
        solid: true,
        ..Default::default()
    };
    let play = |c: &mut Clock, seconds: f64| {
        for _ in 0..(seconds * 60.0) as usize {
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
        }
        c.summary = c.sim().summary(&gpu.client);
    };
    play(&mut c, 2.0);
    s.picture(&mut c, &mut d, &camera, None);
    let (id, pos, push) = (0, [0.9, 0.0], [-0.2, 0.05]);
    c.pending_moons.push(MoonChange::Throw { id, pos, push });
    play(&mut c, 6.0);
    s.picture(&mut c, &mut d, &camera, None);
    s.picture(&mut c, &mut d, &camera, Some("Exploratory"));
    s.picture(&mut c, &mut d, &camera, Some("Exploratory"));
    s.picture(&mut c, &mut d, &camera, Some("Numbers"));
    c.request_seek(gpu, c.run.tick() / 2).unwrap();
    while c.seeking() {
        c.step(0);
    }
    c.summary = c.sim().summary(&gpu.client);
    s.picture(&mut c, &mut d, &camera, None);
    d.show_hud = false;
    s.picture(&mut c, &mut d, &camera, None);
}

/// The ring's own window with moons of all sizes: from where one usually looks, and close
/// to each. `COSMOS_MAPS` has their maps.
#[test]
#[ignore = "writes pictures"]
fn pictures_of_the_moons_in_the_ring() {
    let Some((gpu, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut s = studio(gpu);
    let mut c = Clock::new(gpu, 1_000_000, crate::SEED, None, None, 0).unwrap();
    assert!(c.want_solid(gpu, true));
    let mut d = Display {
        details: false,
        show_hud: false,
        show_guides: false,
        solid: true,
        ..Default::default()
    };
    for (mass, pos) in [
        (4.06e-6, [0.62, 0.35]),
        (4.06e-6, [-0.95, 0.2]),
        (2.29e-5, [0.3, -0.78]),
        (1.29e-4, [-0.4, -0.95]),
        (1.29e-4, [0.95, -0.55]),
    ] {
        let push = [0.0; 2];
        c.pending_moons.push(MoonChange::Add { mass, pos, push });
    }
    for _ in 0..90 {
        let budget = c.plan(1.0 / 60.0);
        c.step(budget);
    }
    let mut camera = Camera::new();
    camera.goal.distance = 2.6;
    camera.now = camera.goal;
    let mut look = |s: &mut Studio, c: &mut Clock, camera: &Camera| {
        s.dry = true;
        for _ in 0..150 {
            s.picture(c, &mut d, camera, None);
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        s.dry = false;
        s.picture(c, &mut d, camera, None);
    };
    look(&mut s, &mut c, &camera);
    // A small one in the hand, close to the ring's edge.
    s.hand = Some(([1.0, -0.62], 4.06e-6));
    camera.goal.target = glam::Vec3::new(1.0, -0.62, 0.006);
    (camera.goal.yaw, camera.goal.pitch) = (-0.95, 0.16);
    camera.goal.distance = 0.10;
    camera.now = camera.goal;
    look(&mut s, &mut c, &camera);
    s.hand = None;
    for m in c.sim().shown_moons(c.tau()) {
        s.line = Some((m.id, 1.0));
        let r = moons::disc_radius(m.gm) as f32;
        camera.goal.target = glam::Vec3::new(m.r.x as f32, m.r.y as f32, m.r.z as f32);
        // From the side where the Sun is, half of it in the light.
        (camera.goal.yaw, camera.goal.pitch) = (-0.35, 0.25);
        camera.goal.distance = 6.0 * r;
        camera.now = camera.goal;
        look(&mut s, &mut c, &camera);
    }
}
