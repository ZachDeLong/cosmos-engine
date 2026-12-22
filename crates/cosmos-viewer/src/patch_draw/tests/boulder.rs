//! Tests of how a boulder in the ring patch is drawn. Part of the tests of
//! `patch_draw`.

use super::*;
use cosmos_gpu::patch::Patch;
use cosmos_gpu::patch::boulder::{Boulder, Moves};

/// The middle of the view, in radii, and how it looks there.
fn view(at: [f64; 2], yaw: f32, pitch: f32, distance: f32) -> Camera {
    let mut camera = Camera::new();
    camera.now = Pose {
        target: (glam::DVec2::from(at) / f64::from(UNIT)).as_vec2().extend(0.0),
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

/// Pictures of a throw at the game's settings, without a window, to look at:
/// `COSMOS_STILLS=DIR cargo test -p cosmos-viewer --release stills -- --ignored`.
#[test]
#[ignore = "writes pictures"]
fn stills() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let dir = std::path::PathBuf::from(std::env::var_os("COSMOS_STILLS").expect("COSMOS_STILLS"));
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut draw = PatchDraw::new(ctx, format);
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let size = (1920, 1080);
    let mut p = clumped(ctx, 60_000, 2500);
    let kept = p.keep(&ctx.client);
    let (s, c) = 165f64.to_radians().sin_cos();
    let throw = Boulder {
        pos: [0.0; 3],
        vel: [250.0 * c, 250.0 * s, 0.0],
        radius: 20.0,
    };
    for (hill, name) in [(0.81, "clumps"), (0.0, "even")] {
        p.go_back(&ctx.client, &kept);
        p.change(hill, 0.5, 10.0);
        if hill == 0.0 {
            go_on(ctx, &mut p, 1500);
        }
        p.put_boulder(&ctx.client, &throw, 1);
        let mut done = 0;
        for (steps, yaw, pitch, distance) in [
            (0, -0.6, 0.40, 300.0),
            (40, 0.52, 0.25, 200.0),
            (40, -0.6, 0.45, 300.0),
            (40, 0.52, 0.55, 300.0),
            (60, 0.3, 0.2, 260.0),
            (500, -0.6, 0.62, 440.0),
        ] {
            go_on(ctx, &mut p, steps - done);
            done = steps;
            let b = p.boulder(&ctx.client).expect("thrown");
            let shown = p.shown(&ctx.client, 0.0);
            let camera = view([b.pos[0], b.pos[1]], yaw, pitch, distance);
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
            let file = format!("{name}-{steps}-{:.0}.png", 100.0 * pitch);
            crate::bench::save_capture(&ctx.device, shot, &dir.join(file), format);
        }
    }
}
