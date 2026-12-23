//! Tests of how a boulder in the ring patch is drawn. Part of the tests of
//! `patch_draw`.

use super::*;
use cosmos_gpu::patch::Patch;
use cosmos_gpu::patch::boulder::{Boulder, Moves};

/// The middle of the view, in radii, and how it looks there.
fn view(at: [f64; 2], yaw: f32, pitch: f32, distance: f32) -> Camera {
    let mut camera = Camera::new();
    camera.now = Pose {
        target: (glam::DVec2::from(at) / f64::from(UNIT))
            .as_vec2()
            .extend(0.0),
        yaw,
        pitch,
        distance: distance / UNIT,
    };
    camera.goal = camera.now;
    camera
}

/// Go on for `steps` steps, with moves as short as the boulder needs.
fn go_on(ctx: &GpuContext, p: &mut Patch, steps: u32) {
    for _ in 0..steps {
        if let Some(b) = p.boulder(&ctx.client) {
            p.divide(Moves::of(1, p.dt(), b.speed()));
        }
        p.step(&ctx.client);
    }
}

/// Pictures of a throw, without a window: `cargo test -p cosmos-viewer --release
/// stills -- --ignored`. `COSMOS_STILLS` is the folder for them and
/// `COSMOS_THROW` is RADIUS,SPEED,DEGREES. `COSMOS_VIEWS` has a
/// STEPS,YAW,PITCH,DISTANCE for each picture, in the order of steps, with
/// spaces between them. With `COSMOS_EVEN` set there is no gravity.
#[test]
#[ignore = "writes pictures"]
fn stills() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let numbers = |s: &str| -> Vec<f64> { s.split(',').map(|x| x.parse().unwrap()).collect() };
    let read = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let dir = std::path::PathBuf::from(read("COSMOS_STILLS"));
    let [radius, speed, heading] = numbers(&read("COSMOS_THROW"))[..] else {
        panic!("RADIUS,SPEED,DEGREES");
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut draw = PatchDraw::new(ctx, format);
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let size = (1920, 1080);
    let mut p = clumped(ctx, 60_000, 2500);
    if std::env::var_os("COSMOS_EVEN").is_some() {
        p.change(0.0, 0.5, 10.0);
        go_on(ctx, &mut p, 1500);
    }
    let (s, c) = heading.to_radians().sin_cos();
    let throw = Boulder {
        pos: [0.0; 3],
        vel: [speed * c, speed * s, 0.0],
        radius,
    };
    if radius > 0.0 {
        p.put_boulder(&ctx.client, &throw, 1);
    }
    let mut done = 0.0;
    for text in read("COSMOS_VIEWS").split_whitespace() {
        let [steps, yaw, pitch, distance] = numbers(text)[..] else {
            panic!("STEPS,YAW,PITCH,DISTANCE");
        };
        go_on(ctx, &mut p, (steps - done) as u32);
        done = steps;
        let at = p.boulder(&ctx.client).map_or([0.0; 3], |b| b.pos);
        let shown = p.shown(&ctx.client, 0.0);
        let camera = view([at[0], at[1]], yaw as f32, pitch as f32, distance as f32);
        let scene = Scene {
            shown: &shown,
            particles: p.len(),
            size: p.setup().size,
            camera: &camera,
            home: [0; 2],
            distance: 1.64,
            exposure: 1.0,
            height: 4.0,
            clumps: 40.0,
            top: 230.0,
            share: 1.0,
        };
        let out = make_texture(&ctx.device, "still", size, 1, format);
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let to = out.create_view(&Default::default());
        let mut time = GpuTime::new(&ctx.device, &ctx.queue);
        draw.encode(ctx, &mut backdrop, &mut enc, &to, size, &scene, &mut time);
        let shot = crate::bench::encode_capture(&ctx.device, &mut enc, &out);
        ctx.queue.submit([enc.finish()]);
        let file = dir.join(format!("{}.png", text.replace(',', "_")));
        crate::bench::save_capture(&ctx.device, shot, &file, format);
    }
}
