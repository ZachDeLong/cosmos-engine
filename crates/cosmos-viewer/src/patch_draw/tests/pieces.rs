//! What must hold of the pieces of ice (research/notes/ring-pieces.md, section
//! 3), measured in pictures.

use super::*;
use crate::patch_shapes::{SHAPES, SIDE};
use cosmos_gpu::patch::{Patch, Setup};

/// As in `shaders/cosmos-patch/src/shape.rs`.
const LEAST: f32 = 0.76;
const MOST: f32 = 1.16;

fn half(b: [u8; 2]) -> f32 {
    let b = u16::from_le_bytes(b);
    let (sign, e, m) = (b >> 15, (b >> 10 & 31) as i32, (b & 1023) as f32);
    let x = match e {
        0 => m * 2.0f32.powi(-24),
        _ => (1.0 + m / 1024.0) * 2.0f32.powi(e - 15),
    };
    if sign == 1 { -x } else { x }
}

/// Every pixel of a texture whose texels are `wide` bytes.
fn read(ctx: &GpuContext, t: &wgpu::Texture, wide: usize) -> Vec<Vec<u8>> {
    let mut enc = ctx.device.create_command_encoder(&Default::default());
    let c = crate::bench::encode_capture(&ctx.device, &mut enc, t);
    ctx.queue.submit([enc.finish()]);
    let all = c.buffer.slice(..);
    all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
    done.expect("poll");
    let data = all.get_mapped_range().expect("mapped");
    data.chunks(c.row as usize)
        .map(|r| r[..c.width as usize * wide].to_vec())
        .collect()
}

/// The light of every pixel before the tone curve.
fn light(ctx: &GpuContext, draw: &PatchDraw) -> Vec<Vec3> {
    let rows = read(ctx, &draw.targets.as_ref().expect("made").hdr_texture, 8);
    let one = |p: &[u8; 8]| Vec3::from_array([0, 2, 4].map(|k| half([p[k], p[k + 1]])));
    rows.iter()
        .flat_map(|r| r.as_chunks::<8>().0.iter().map(one))
        .collect()
}

fn setup(size: f64) -> Setup {
    Setup {
        size,
        steps: 500,
        restitution: 0.5,
        measure: false,
        hill: 0.0,
        contacts: true,
        push: 0.0,
    }
}

fn camera(yaw: f32, pitch: f32, distance: f32) -> Camera {
    let mut camera = Camera::new();
    camera.now = Pose {
        target: Vec3::ZERO,
        yaw,
        pitch,
        distance: distance / UNIT,
    };
    camera
}

fn scene<'a>(shown: &'a Shown, n: usize, size: f64, camera: &'a Camera) -> Scene<'a> {
    Scene {
        shown,
        particles: n,
        sizes: None,
        size,
        camera,
        home: [0; 2],
        distance: 1.6,
        exposure: 1.0,
        height: 1.8,
        clumps: 40.0,
        top: HEIGHT,
        share: 1.0,
    }
}

fn save(path: &std::path::Path, size: (u32, u32), rows: &[u8], row: usize) {
    let file = std::fs::File::create(path).expect("file");
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    png.set_color(png::ColorType::Rgba);
    png.set_compression(png::Compression::Fast);
    let mut all = Vec::with_capacity((4 * size.0 * size.1) as usize);
    for line in rows.chunks(row).take(size.1 as usize) {
        all.extend_from_slice(&line[..4 * size.0 as usize]);
    }
    for p in all.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
    let mut w = png.write_header().expect("header");
    w.write_image_data(&all).expect("picture");
}

/// The Sun's height and where it stands, for the camera.
fn sun() -> (f32, f32) {
    let s = SUN.normalize();
    (s.y.atan2(s.x), s.z.asin())
}

/// The seven places of `scripts/ring-pieces-sheet.py`, quicker, into the folder
/// `COSMOS_OUT`: `cargo test -p cosmos-viewer --release seven_places -- --ignored`.
/// `COSMOS_ONLY` picks some by a part of their name, `COSMOS_SIZES` is the largest
/// radius over the smallest.
#[test]
#[ignore = "pictures to look at"]
fn seven_places() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let out = std::path::PathBuf::from(std::env::var_os("COSMOS_OUT").expect("COSMOS_OUT"));
    std::fs::create_dir_all(&out).expect("folder");
    let only = std::env::var("COSMOS_ONLY").unwrap_or_default();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let mut draw = PatchDraw::new(ctx, format);
    draw.simple = std::env::var_os("COSMOS_SIMPLE").is_some();
    let (n, size) = (60_000, (2560, 1440));
    let ratio = std::env::var("COSMOS_SIZES").map_or(1.0, |r| r.parse().expect("a number"));
    let sizes = (ratio > 1.0).then(|| Sizes::new(ratio));
    let mut patch = clumped_of(ctx, n, 700, sizes);
    let shown = patch.shown(&ctx.client, 0.0);
    let (to_sun, high) = sun();
    for (name, yaw, pitch, distance) in [
        ("1-default", 0.52, 0.25, 200.0),
        ("2-very-near", 0.52, 0.35, 9.0),
        ("3-against", to_sun + std::f32::consts::PI, 0.08, 70.0),
        ("4-behind", to_sun, high, 60.0),
        ("5-above", 0.52, 1.5, 90.0),
        ("6-near", 0.52, 0.30, 30.0),
        ("7-far", 4.0, 0.4, 1400.0),
    ] {
        if !name.contains(&only) {
            continue;
        }
        let camera = camera(yaw, pitch, distance);
        let mut scene = scene(&shown, n, patch.setup().size, &camera);
        scene.sizes = sizes;
        let ([color, _], row) = frame(ctx, &mut draw, &mut backdrop, size, &scene);
        save(&out.join(format!("{name}.png")), size, &color, row);
    }
}

/// No lump leaves the shell around its sphere (S1).
#[test]
fn lumps_keep_to_their_spheres() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let draw = PatchDraw::new(ctx, wgpu::TextureFormat::Rgba8UnormSrgb);
    for k in 0..SHAPES {
        let all = heights(ctx, &draw.shapes.lumps, k);
        let (lo, hi) = (all.iter()).fold((9.0f32, 0.0f32), |(a, b), h| (a.min(*h), b.max(*h)));
        let mean = all.iter().sum::<f32>() / all.len() as f32;
        let share = |f: &dyn Fn(f32) -> bool| {
            100.0 * all.iter().filter(|h| f(**h)).count() as f32 / all.len() as f32
        };
        println!(
            "lump {k}: {lo:.3} to {hi:.3}, mean {mean:.3}, {:.1}% over 1.11, {:.1}% under 0.83",
            share(&|h| h > 1.11),
            share(&|h| h < 0.83)
        );
        assert!(lo >= LEAST && hi <= MOST, "lump {k}: {lo} to {hi}");
        assert!(hi - lo > 0.15, "lump {k} is a ball: {lo} to {hi}");
    }
}

/// Finds `patch_shapes::SCALE`.
#[test]
#[ignore = "only when the lumps change"]
fn sizes_of_the_lumps() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let device = &ctx.device;
    let module = cosmos_gpu::render::rust_shader(device, "cosmos-patch", PATCH_SPV);
    let mut scale = [1.0; SHAPES as usize];
    for _ in 0..8 {
        let made = Shapes::with(device, &ctx.queue, &module, scale);
        for (k, s) in (0..).zip(&mut scale) {
            let all = heights(ctx, &made.lumps, k);
            let now = shows(&all).sqrt();
            // From 0.97 to 1.03 of it, in no order.
            let own = 0.97 + 0.06 * ((k * 7 % SHAPES) as f32 / (SHAPES - 1) as f32);
            // Cells at the edge count as a whole: 2% too much.
            *s *= (0.997 * own / now).powf(1.3);
        }
    }
    println!("{scale:.3?}");
}

/// Area of the outline of a lump with these heights over that of its sphere, from
/// nine sides.
fn shows(all: &[f32]) -> f32 {
    let of = |i: usize| 2.0 * (i as f32 + 0.5) / SIDE as f32 - 1.0;
    let side = SIDE as usize;
    let mut points = Vec::new();
    for face in 0..6 {
        for (i, j) in (0..side).flat_map(|i| (0..side).map(move |j| (i, j))) {
            let (s, t) = (of(j), of(i));
            let n = match face {
                0 => Vec3::new(1.0, -t, -s),
                1 => Vec3::new(-1.0, -t, s),
                2 => Vec3::new(s, 1.0, t),
                3 => Vec3::new(s, -1.0, -t),
                4 => Vec3::new(s, -t, 1.0),
                _ => Vec3::new(-s, -t, -1.0),
            };
            points.push(n.normalize() * all[(face * side + i) * side + j]);
        }
    }
    let mut sum = 0.0;
    for k in 0..9 {
        let z = 1.0 - (k as f32 + 0.5) / 9.0;
        let (r, turn) = ((1.0 - z * z).sqrt(), 2.399_963 * k as f32);
        let from = Vec3::new(r * turn.cos(), r * turn.sin(), z);
        let a = from.cross(Vec3::X).normalize();
        let b = from.cross(a);
        // Cells of the picture that some of it is in.
        let mut seen = vec![false; 160 * 160];
        for p in &points {
            let at = |x: f32| ((x / 1.25 + 1.0) * 80.0) as usize;
            seen[at(p.dot(b)) * 160 + at(p.dot(a))] = true;
        }
        let cells = seen.iter().filter(|s| **s).count() as f32;
        sum += cells * (1.25f32 / 80.0).powi(2) / std::f32::consts::PI;
    }
    sum / 9.0
}

/// How far out lump `k` is, over all six sides of its cube.
fn heights(ctx: &GpuContext, lumps: &wgpu::Texture, k: u32) -> Vec<f32> {
    let row = (SIDE * 8).next_multiple_of(256);
    let mut enc = ctx.device.create_command_encoder(&Default::default());
    let buffer = ctx.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("a lump"),
        size: u64::from(6 * row * SIDE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: 6 * k,
            },
            ..lumps.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIDE),
            },
        },
        wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 6,
        },
    );
    ctx.queue.submit([enc.finish()]);
    let all = buffer.slice(..);
    all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
    done.expect("poll");
    let data = all.get_mapped_range().expect("mapped");
    let texels = data.as_chunks::<8>().0.iter();
    texels.map(|t| half([t[6], t[7]])).collect()
}

/// Pieces far enough apart to stand alone, on a square of `side` times `side`.
fn alone(ctx: &GpuContext, side: usize, apart: f32) -> (Patch, f64) {
    let size = (side as f32 * apart) as f64;
    let at = |k: usize| (k as f32 + 0.5 - 0.5 * side as f32) * apart;
    let pos: Vec<[f32; 3]> = (0..side * side)
        .map(|k| [at(k % side), at(k / side), 0.0])
        .collect();
    let still = vec![[0.0; 3]; pos.len()];
    let patch = Patch::new(&ctx.client, setup(size), &pos, &still).expect("patch");
    (patch, size)
}

/// Places of the pixels of every sphere number in a picture.
type Outlines = std::collections::BTreeMap<u32, Vec<[f32; 2]>>;

fn outlines(shot: &Shot) -> Outlines {
    let mut seen = Outlines::new();
    for (k, id) in (0..).zip(&shot.ids) {
        if *id != 0 {
            let at = [(k % shot.size.0) as f32, (k / shot.size.0) as f32];
            seen.entry(*id).or_default().push(at);
        }
    }
    seen
}

/// Area and outline of lone pieces against their spheres (S4, S5).
#[test]
fn the_lumps_are_as_large_as_their_spheres() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let mut draw = PatchDraw::new(ctx, format);
    let (mut patch, size) = alone(ctx, 48, 5.0);
    let shown = patch.shown(&ctx.client, 0.0);
    let mut camera = camera(0.0, 1.5607, 6000.0);
    // From so far away every piece is seen from straight above.
    camera.fov_y = 2.0 * (0.5 * size as f32 / 6000.0).atan();
    let picture = (3000, 3000);
    let scene = scene(&shown, 48 * 48, size, &camera);
    let shot = shoot(ctx, &mut draw, &mut backdrop, picture, &scene);
    let px = 3000.0 / size as f32;
    let (mut areas, mut uneven) = (Vec::new(), Vec::new());
    let mut thins = Vec::new();
    for at in outlines(&shot).values() {
        let n = at.len() as f32;
        let mid = (at.iter()).fold([0.0; 2], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n]);
        let edge = |q: &[f32; 2]| [0.0, 2999.0].contains(&q[0]) || [0.0, 2999.0].contains(&q[1]);
        if at.iter().any(edge) {
            continue;
        }
        areas.push(n / (std::f32::consts::PI * px * px));
        // The furthest pixel in each of 48 directions.
        let mut far = [0.0f32; 48];
        for p in at {
            let (x, y) = (p[0] - mid[0], p[1] - mid[1]);
            let k = ((y.atan2(x) / std::f32::consts::TAU + 1.0) * 48.0) as usize % 48;
            far[k] = far[k].max(x.hypot(y));
        }
        let mean = far.iter().sum::<f32>() / 48.0;
        let off = far.iter().map(|r| (r / mean - 1.0).powi(2)).sum::<f32>() / 48.0;
        uneven.push(off.sqrt());
        let across: Vec<f32> = (0..24).map(|k| far[k] + far[k + 24]).collect();
        let (lo, hi) = (across.iter()).fold((1e9f32, 0.0f32), |(a, b), w| (a.min(*w), b.max(*w)));
        thins.push(lo / hi);
    }
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let (area, off, thin) = (mean(&areas), mean(&uneven), mean(&thins));
    let spread =
        (areas.iter().map(|a| (a / area - 1.0).powi(2)).sum::<f32>() / areas.len() as f32).sqrt();
    println!(
        "{} pieces: area {area:.3} of the sphere's, spread {spread:.3}, outline uneven by \
         {off:.3}, narrow over wide {thin:.3}",
        areas.len()
    );
    assert!(areas.len() > 2000, "{} pieces", areas.len());
    assert!((area - 1.0).abs() < 0.03, "area {area}");
    let mut sorted = thins.clone();
    sorted.sort_by(f32::total_cmp);
    let tenth = sorted[sorted.len() / 10];
    println!("narrow over wide, the narrowest tenth: under {tenth:.3}");
    assert!(off > 0.09, "too round: {off}");
    assert!(tenth < 0.72, "none is flat or long: {tenth}");
}

/// Where a camera stands that sees the pieces at the angle `degrees` to the Sun:
/// from it on, over the top and down on the other side.
fn at_angle(degrees: f32) -> (f32, f32) {
    let (to_sun, high) = sun();
    let up = high + degrees.to_radians();
    match up < std::f32::consts::FRAC_PI_2 {
        true => (to_sun, up),
        false => (to_sun + std::f32::consts::PI, std::f32::consts::PI - up),
    }
}

/// The light of single pieces by the angle between Sun and eye, large and small
/// on the screen (L1, L2, F1, C1). There is no planet and nothing beside them.
#[test]
fn a_piece_sends_light_back_as_the_ring_does() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let mut draw = PatchDraw::new(ctx, format);
    let (side, apart) = (40, 8.0);
    let (mut patch, size) = alone(ctx, side, apart);
    let n = side * side;
    let shown = patch.shown(&ctx.client, 0.0);
    let away = 5000.0;
    // The light of piece `k` of a row, over that of a white disc, with a radius
    // of `px` pixels. All together it is as if each were a flat disc.
    let mut one = |k: usize, degrees: f32, px: f32| -> Vec3 {
        let (yaw, pitch) = at_angle(degrees);
        let wide = (2.6 * px).ceil() as u32 + 4;
        let mut camera = camera(yaw, pitch, away);
        // Another part of a pixel for each, or small ones would all be cut alike.
        let part = |s: f32| ((k as f32 + 0.5) * s).fract() / px;
        let off = Vec3::new(part(0.618), part(0.755), 0.0);
        let at = Vec3::new((k as f32 - 11.5) * apart, 0.5 * apart, 0.0);
        camera.now.target = (at + off) / UNIT;
        camera.fov_y = 2.0 * (0.5 * wide as f32 / (px * away)).atan();
        let mut scene = scene(&shown, n, size, &camera);
        scene.distance = 1e4;
        let _ = frame(ctx, &mut draw, &mut backdrop, (wide, wide), &scene);
        let sum: Vec3 = light(ctx, &draw).into_iter().sum();
        sum / (std::f32::consts::PI * px * px)
    };
    let bright = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let mut mean = |degrees: f32, px: f32| -> Vec3 {
        (0..24).map(|k| one(k, degrees, px)).sum::<Vec3>() / 24.0
    };
    let law = |a: f32| ((180.0 - a) / 174.0).powf(3.09);
    let (first, first_small) = (mean(6.0, 100.0), mean(6.0, 3.0));
    println!("at 6 degrees: large {first:.3}, small {first_small:.3}");
    let mut wrong = Vec::new();
    for (degrees, within) in [(30.0, 1.25), (60.0, 1.25), (90.0, 1.25), (120.0, 1.6)] {
        let (large, small) = (mean(degrees, 100.0), mean(degrees, 3.0));
        let (a, b) = (
            bright(large) / bright(first),
            bright(small) / bright(first_small),
        );
        let like = bright(small) / bright(large);
        println!(
            "at {degrees}: large {a:.3}, small {b:.3}, law {:.3}; small over large {like:.3}",
            law(degrees)
        );
        for x in [a, b] {
            let off = (x / law(degrees)).max(law(degrees) / x);
            if off > within {
                wrong.push(format!("{x} and not {} at {degrees}", law(degrees)));
            }
        }
        if (like - 1.0).abs() > 0.10 {
            wrong.push(format!("small ones {like} times as bright at {degrees}"));
        }
    }
    // Nor does it jump on the way from small to large.
    for degrees in [30.0, 80.0] {
        let sizes = [2.0, 3.0, 4.0, 5.0, 6.0, 12.0, 30.0];
        let large = bright(mean(degrees, 100.0));
        let all = sizes.map(|px| bright(mean(degrees, px)) / large);
        println!("at {degrees}, {sizes:?} pixels: {all:.3?} of the light of 100");
        if all.iter().any(|x| (x - 1.0).abs() > 0.10) {
            wrong.push(format!("{all:?} at {degrees}"));
        }
    }
    let (at_0, at_02, at_2) = (mean(0.0, 100.0), mean(0.2, 100.0), mean(2.0, 100.0));
    let [a, b] = [at_0, at_02].map(|c| bright(c) / bright(at_2) - 1.0);
    println!("opposite the Sun: {a:.3} more than at 2 degrees, {b:.3} at 0.2");
    if !(0.20..0.32).contains(&a) || !(0.35..0.68).contains(&(b / a)) {
        wrong.push(format!("opposite the Sun: {a}, {b} at 0.2 degrees"));
    }
    let c = mean(30.0, 100.0);
    let (red, blue) = (c.x / c.y, c.z / c.y);
    println!("colour: red {red:.3}, blue {blue:.3} over green");
    if (red - 1.11).abs() > 0.05 || (blue - 0.75).abs() > 0.05 {
        wrong.push(format!("colour {red}, {blue}"));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Pairs that touch in the run are drawn against each other, and pairs further
/// apart than the relief of both can reach never are (S2, S3).
#[test]
fn what_touches_on_the_screen_touches_in_the_run() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let mut draw = PatchDraw::new(ctx, format);
    let (side, apart) = (20, 6.0);
    let size = side as f64 * apart as f64;
    // The second just over the 0.32 of the note, seen so near that 0.01 is more
    // than a pixel.
    for (gap, touch) in [(0.0, true), (0.33, false)] {
        let mut pos = Vec::new();
        for k in 0..side * side {
            let at = |k: usize| (k as f32 + 0.5 - 0.5 * side as f32) * apart;
            let turn = 2.399_963 * k as f32;
            let half = 0.5 * (2.0 + gap - if touch { 1e-3 } else { 0.0 });
            let (x, y) = (half * turn.cos(), half * turn.sin());
            pos.push([at(k % side) + x, at(k / side) + y, 0.0]);
            pos.push([at(k % side) - x, at(k / side) - y, 0.0]);
        }
        let still = vec![[0.0; 3]; pos.len()];
        let mut patch = Patch::new(&ctx.client, setup(size), &pos, &still).expect("patch");
        let pairs = patch.touching(&ctx.client, 0.0).expect("pairs");
        assert_eq!(pairs.len(), if touch { side * side } else { 0 });
        let shown = patch.shown(&ctx.client, 0.0);
        let mut camera = camera(0.0, 1.5607, 6000.0);
        camera.fov_y = 2.0 * (0.5 * size as f32 / 6000.0).atan();
        let scene = scene(&shown, pos.len(), size, &camera);
        let shot = shoot(ctx, &mut draw, &mut backdrop, (3000, 3000), &scene);
        let px = 3000.0 / size as f32;
        // Every piece, with its middle in the run as the picture has it.
        let all = outlines(&shot);
        let whole: Vec<_> = all
            .values()
            .filter(|v| v.len() as f32 > 1.5 * px * px)
            .collect();
        let middle = |v: &[[f32; 2]]| {
            let sum = v.iter().fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
            sum.map(|s| s / v.len() as f32)
        };
        let middles: Vec<_> = whole.iter().map(|v| middle(v)).collect();
        let mut gaps = Vec::new();
        for (k, a) in middles.iter().enumerate() {
            for b in &middles[k + 1..] {
                let (x, y) = (b[0] - a[0], b[1] - a[1]);
                if x.hypot(y) > 3.0 * px {
                    continue;
                }
                // Pixels of neither along the line from one to the other.
                let steps = (4.0 * x.hypot(y)) as usize;
                let free = (0..steps).filter(|s| {
                    let t = *s as f32 / steps as f32;
                    let u = (a[0] + x * t).round() as u32;
                    let v = (a[1] + y * t).round() as u32;
                    shot.ids[(v * 3000 + u) as usize] == 0
                });
                gaps.push(free.count() as f32 / 4.0 / px);
            }
        }
        if !touch {
            // Four by four pairs at a time, 125 pixels to a radius.
            camera.fov_y = 2.0 * (12.0f32 / 6000.0).atan();
            for k in 0..25 {
                let at = |k: i32| (k - 2) as f32 * 4.0 * apart;
                camera.now.target = Vec3::new(at(k % 5), at(k / 5), 0.0) / UNIT;
                let scene = self::scene(&shown, pos.len(), size, &camera);
                let shot = shoot(ctx, &mut draw, &mut backdrop, (3000, 3000), &scene);
                let id = |x: usize, y: usize| shot.ids[y * 3000 + x];
                for (x, y) in (0..2999).flat_map(|y| (0..2999).map(move |x| (x, y))) {
                    let one = id(x, y);
                    let other = |b: u32| one != 0 && b != 0 && one != b;
                    assert!(
                        !other(id(x + 1, y)) && !other(id(x, y + 1)),
                        "a pair {gap} apart is drawn touching"
                    );
                }
            }
        }
        gaps.sort_by(f32::total_cmp);
        let of = |share: f32| gaps[((gaps.len() - 1) as f32 * share) as usize];
        println!(
            "{} pairs {gap} apart in the run: on the screen half at most {:.3}, 90% {:.3}, all {:.3}",
            gaps.len(),
            of(0.5),
            of(0.9),
            of(1.0)
        );
        assert!(gaps.len() > 300, "{} pairs", gaps.len());
        if touch {
            assert!(of(0.5) <= 0.12 && of(1.0) <= 0.48, "{gaps:?}");
        }
    }
}

/// Pieces hardly differ in colour (C2), and what the Sun does not reach has the
/// light of the planet (L3).
#[test]
fn shade_is_not_black_and_pieces_are_of_one_colour() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let mut draw = PatchDraw::new(ctx, format);
    let (side, apart) = (20, 8.0);
    let (mut patch, size) = alone(ctx, side, apart);
    let n = side * side;
    let shown = patch.shown(&ctx.client, 0.0);
    let bright = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let px = 40.0;
    let shot = (2.6 * px) as u32;
    let mut one = |k: usize, yaw: f32, pitch: f32, distance: f64| {
        let at = |k: usize| (k as f32 - 0.5 * side as f32 + 0.5) * apart;
        let mut camera = camera(yaw, pitch, 5000.0);
        camera.now.target = Vec3::new(at(k % side), at(k / side), 0.0) / UNIT;
        camera.fov_y = 2.0 * (0.5 * shot as f32 / (px * 5000.0)).atan();
        let mut scene = scene(&shown, n, size, &camera);
        scene.distance = distance as _;
        let (read, row) = frame(ctx, &mut draw, &mut backdrop, (shot, shot), &scene);
        let ids: Vec<u32> = (read[1].chunks(row))
            .flat_map(|r| r.as_chunks::<4>().0[..shot as usize].to_vec())
            .map(u32::from_le_bytes)
            .collect();
        let all = light(ctx, &draw).into_iter().zip(ids);
        all.filter(|p| p.1 != 0).map(|p| p.0).collect::<Vec<_>>()
    };
    let mean = |v: &[Vec3]| v.iter().sum::<Vec3>() / v.len() as f32;
    let rms = |v: &[f32]| {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x / m - 1.0).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    };

    // The Sun behind the camera, but not so exactly that the bright spot opposite
    // it is in view: only their colour and shape make a difference,
    // so the brightest tenth of each, which faces the Sun.
    let (to_sun, up) = sun();
    let top = |mut v: Vec<Vec3>| {
        v.sort_by(|a, b| bright(*b).total_cmp(&bright(*a)));
        mean(&v[v.len() / 50..v.len() / 8])
    };
    let sunny: Vec<Vec3> = (0..150)
        .map(|k| top(one(k, to_sun, up + 0.05, 1e4)))
        .collect();
    let tint = rms(&sunny.iter().map(|c| c.z / c.x).collect::<Vec<_>>());
    let light = rms(&sunny.iter().map(|c| bright(*c)).collect::<Vec<_>>());
    println!("between pieces: blue over red {tint:.4}, brightness {light:.4}");

    // From the planet, a little below the ring's plane, where the side turned
    // away from the Sun shows most.
    let full = mean(&sunny);
    let mut shades = Vec::new();
    let mut darkest = f32::MAX;
    for k in 0..60 {
        let mut v: Vec<f32> = one(k, std::f32::consts::PI, -0.35, 1.6)
            .into_iter()
            .map(|c| bright(c) / bright(full))
            .collect();
        v.sort_by(f32::total_cmp);
        darkest = darkest.min(v[0]);
        // Without what the Sun still reaches at the rim.
        shades.push(v[v.len() * 6 / 10]);
    }
    shades.sort_by(f32::total_cmp);
    println!(
        "shade facing the planet: {:.3} to {:.3} of full sunlight, half under {:.3}, darkest pixel {darkest:.4}",
        shades[3], shades[56], shades[30]
    );
    assert!(tint <= 0.03, "{tint}");
    assert!((0.08..=0.15).contains(&light), "{light}");
    assert!(darkest > 0.0, "black");
    assert!(shades[3] >= 0.03 && shades[56] <= 0.10, "{shades:?}");
}

/// Pieces of many sizes are drawn as large as they collide: pairs of a small and a
/// large one that just touch in the run touch on the screen, and those further
/// apart than their relief do not (S2, S3 of research/notes/ring-sizes.md).
#[test]
fn unequal_pairs_touch_on_the_screen_when_they_touch() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
    let mut draw = PatchDraw::new(ctx, format);
    let sizes = Sizes::new(10.0);
    let (side, apart) = (16usize, 22.0f32);
    let size = f64::from(side as f32 * apart);
    for (gap, touch) in [(-1e-3, true), (0.33, false)] {
        let mut pos = Vec::new();
        for k in 0..side * side {
            let at = |k: usize| (k as f32 + 0.5 - 0.5 * side as f32) * apart;
            let [a, b] = [2 * k, 2 * k + 1].map(|k| sizes.radius(k as u32) as f32);
            let long = a + b + gap * 0.5 * (a + b);
            let turn = 2.399_963 * k as f32;
            let (x, y) = (0.5 * long * turn.cos(), 0.5 * long * turn.sin());
            pos.push([at(k % side) + x, at(k / side) + y, 0.0]);
            pos.push([at(k % side) - x, at(k / side) - y, 0.0]);
        }
        let still = vec![[0.0; 3]; pos.len()];
        let made = Patch::with_sizes(&ctx.client, setup(size), Some(sizes), &pos, &still);
        let mut patch = made.expect("patch");
        let pairs = patch.touching(&ctx.client, 0.0).expect("pairs");
        assert_eq!(pairs.len(), if touch { side * side } else { 0 });
        let shown = patch.shown(&ctx.client, 0.0);
        let (mut gaps, mut areas) = (Vec::new(), Vec::new());
        let n = pos.len();
        let mut camera = camera(0.0, 1.5607, 6000.0);
        // One pair at a time, as large as fits.
        for k in 0..side * side {
            let (a, b) = (Vec3::from(pos[2 * k]), Vec3::from(pos[2 * k + 1]));
            let [ra, rb] = [2 * k, 2 * k + 1].map(|k| sizes.radius(k as u32) as f32);
            let wide = (a - b).length() + 1.2 * (ra + rb);
            camera.now.target = 0.5 * (a + b) / UNIT;
            camera.fov_y = 2.0 * (0.5 * wide / 6000.0).atan();
            let mut scene = scene(&shown, n, size, &camera);
            scene.sizes = Some(sizes);
            let shot = shoot(ctx, &mut draw, &mut backdrop, (600, 600), &scene);
            let px = 600.0 / wide;
            let all = outlines(&shot);
            let mut whole: Vec<_> = all.values().collect();
            whole.sort_by_key(|v| std::cmp::Reverse(v.len()));
            assert!(whole.len() >= 2, "pair {k}: {} pieces", whole.len());
            let seen = (whole[0].len() + whole[1].len()) as f32 / (px * px);
            areas.push(seen / (std::f32::consts::PI * (ra * ra + rb * rb)));
            let id = |x: usize, y: usize| shot.ids[y * 600 + x];
            // The shortest way from one to the other on the screen, in mean radii.
            let edge = |v: &Vec<[f32; 2]>| -> Vec<[f32; 2]> {
                let out = |p: &&[f32; 2]| {
                    let (x, y) = (p[0] as usize, p[1] as usize);
                    let own = id(x, y);
                    let beside = [(x.max(1) - 1, y), ((x + 1).min(599), y)];
                    let above = [(x, y.max(1) - 1), (x, (y + 1).min(599))];
                    beside.iter().chain(&above).any(|q| id(q.0, q.1) != own)
                };
                v.iter().filter(out).copied().collect()
            };
            let (p, q) = (edge(whole[0]), edge(whole[1]));
            let near = p.iter().flat_map(|a| q.iter().map(move |b| (a, b)));
            let near = near.map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]));
            let near = (near.fold(f32::MAX, f32::min) - 1.0).max(0.0);
            gaps.push(near / px / (0.5 * (ra + rb)));
        }
        gaps.sort_by(f32::total_cmp);
        let (half, most) = (gaps[gaps.len() / 2], gaps[gaps.len() - 1]);
        let area = areas.iter().sum::<f32>() / areas.len() as f32;
        println!(
            "{} pairs {gap} apart: on the screen {:.3} at least, half {half:.3}, all {most:.3}; \
             area {area:.3}",
            gaps.len(),
            gaps[0]
        );
        match touch {
            true => assert!(half <= 0.12 && most <= 0.48, "{gaps:?}"),
            false => assert!(gaps[0] > 0.0, "a pair {gap} apart is drawn touching"),
        }
        // A piece 24 pixels large gains up to half a pixel all around, and is right
        // (`the_lumps_are_as_large_as_their_spheres`). One of 130 is then too small.
        assert!((area - 1.0).abs() < 0.06, "{area}");
    }
}

/// How long the card takes to make the lumps, and that it is still there. In one
/// piece the built-in graphics of a Ryzen were reset over it:
/// `VK_LOADER_DRIVERS_SELECT='*amd*' cargo test -p cosmos-viewer --release
/// lumps_are_made_in_small_pieces -- --nocapture`.
#[test]
fn lumps_are_made_in_small_pieces() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let begin = std::time::Instant::now();
    let draw = PatchDraw::new(ctx, wgpu::TextureFormat::Rgba8UnormSrgb);
    let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
    done.expect("the card is lost");
    println!("ready after {:.2} s", begin.elapsed().as_secs_f64());
    // The last one was made as well.
    let all = heights(ctx, &draw.shapes.lumps, SHAPES - 1);
    assert!(all.iter().all(|h| (LEAST..=MOST).contains(h)));
}
