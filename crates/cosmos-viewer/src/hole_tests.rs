//! Whether light and matter go around the hole as they should, against known
//! numbers, against sums that share nothing with the shaders, and against the
//! reference in `cosmos_reference::kerr`. The full measurement is EXP-060
//! (docs/validation/black-hole-spin-protocol.md, `examples/hole_proof`).

use super::*;
use cosmos_reference::kerr::{Kerr, Origin, State, Stop};
use std::f64::consts::PI;

const CRITICAL: f64 = 5.196_152_422_706_632;

/// How a ray that comes from far away with this b ends: how far it turned about
/// the hole in all, and whether it got away.
fn from_far(b: f64, step: f64) -> (f64, bool) {
    let mut s = ray::Ray {
        u: 0.0,
        w: 1.0 / b,
        du: 0.0,
        dw: 0.0,
        late: 0.0,
    };
    let mut phi = 0.0;
    loop {
        let h = ray::stride(s.w) * step;
        let n = s.step(h, 1.0 / b);
        if n.u >= 0.5 {
            // The horizon, between the two ends of the step.
            return (phi + h * (0.5 - s.u) / (n.u - s.u), false);
        }
        if n.u <= 0.0 {
            let part = s.to_far().min(h);
            let n = s.step(part, 1.0 / b);
            return (phi + part + n.u / -n.w, true);
        }
        phi += h;
        s = n;
        assert!(phi < 60.0);
    }
}

/// The turn of a ray that gets away, as an integral over the radius: the way it
/// is done on paper, without `ray.rs`. With u = (1 - x²) / p the root at the
/// closest point `p` goes away.
fn on_paper(b: f64) -> f64 {
    // The closest point: p³ = b² (p - 2), the largest root.
    let mut p = b;
    for _ in 0..200 {
        p -= (p * p * p - b * b * (p - 2.0)) / (3.0 * p * p - b * b);
    }
    let up = 1.0 / p;
    let n = 400_000;
    let mut sum = 0.0;
    for k in 0..n {
        let x = (k as f64 + 0.5) / n as f64;
        let u = up * (1.0 - x * x);
        // (1/b² - u² + 2u³) / (up - u), divided out by hand.
        let rest = (up + u) - 2.0 * (up * up + up * u + u * u);
        sum += 2.0 * (up / rest).sqrt() / n as f64;
    }
    2.0 * sum
}

#[test]
fn light_bends_as_on_paper() {
    for b in [5.2, 5.25, 5.5, 6.0, 8.0, 12.0, 40.0, 300.0] {
        let (phi, away) = from_far(b, 1.0);
        let paper = on_paper(b);
        assert!(away);
        println!("b {b}: bent by {:.9}, on paper {:.9}", phi - PI, paper - PI);
        // Near the edge of the shadow the smallest change of b turns light much
        // further, so what counts there is how far b itself would have to be off.
        // Elsewhere it is the angle: a hundredth of a pixel is 6e-6.
        let slope = (on_paper(b * 1.000_01) - paper) / (b * 0.000_01);
        let off = (phi - paper) / slope;
        assert!(
            off.abs() < 1e-5 * b || (phi - paper).abs() < 6e-6,
            "{b}: off by {off}"
        );
        // With steps a tenth as long nothing is left of that.
        assert!((from_far(b, 0.1).0 - paper).abs() < 1e-6, "{b}");
    }
    // Far out: 4/b, and the terms after it.
    for b in [1e3f64, 1e4, 1e5] {
        let x = 1.0 / b;
        let series = 4.0 * x + 3.75 * PI * x * x + 128.0 / 3.0 * x.powi(3);
        let bent = from_far(b, 0.1).0 - PI;
        println!("b {b}: {bent:.6e} by the ray, {series:.6e} by the series");
        assert!((bent / series - 1.0).abs() < 1e-3, "{b}");
    }
    // Starlight past the edge of the Sun: 1.75 seconds of arc.
    let sun = 695_700.0 / 1.476_625;
    let bent = (from_far(sun, 0.05).0 - PI).to_degrees() * 3600.0;
    println!("at the edge of the Sun: {bent:.3} seconds of arc");
    assert!((bent - 1.751).abs() < 0.004, "{bent}");
}

#[test]
fn the_shadow_has_its_known_size() {
    let (mut a, mut b) = (5.0, 5.5);
    for _ in 0..45 {
        let c = 0.5 * (a + b);
        if from_far(c, 1.0).1 {
            b = c;
        } else {
            a = c;
        }
    }
    println!("edge of the shadow at b = {a:.7}, 3 sqrt(3) = {CRITICAL:.7}");
    assert!((a - CRITICAL).abs() < 1e-5);
    // Near the edge light turns by a known logarithm (Darwin 1959).
    for turned in [PI, 2.0 * PI, 3.0 * PI] {
        let k = 216.0 * (7.0 - 4.0 * 3f64.sqrt()) * (-PI).exp();
        let b = CRITICAL * (1.0 + k * (-turned).exp());
        let bent = from_far(b, 1.0).0 - PI;
        println!("b {b:.7}: bent by {bent:.4}, {turned:.4} by the logarithm");
        // It is the first term of a series in b / (3 sqrt(3)) - 1.
        assert!((bent - turned).abs() < 3.0 * (b / CRITICAL - 1.0) + 0.02);
    }
    // As an eye that hovers at r sees it. At the photon sphere it is half the sky.
    assert!((shadow(3.0 + 1e-12).to_degrees() - 90.0).abs() < 1e-3);
    for r0 in [3.1, 4.0, 6.0, 36.0, 1000.0] {
        let away = |psi: f64| {
            let (sin, cos) = psi.sin_cos();
            let mut s = ray::start(r0, cos, sin);
            let b = ray::one_over_b(r0, sin);
            for _ in 0..4000 {
                s = s.step(ray::stride(s.w), b);
                if s.u >= 0.5 {
                    return false;
                }
                if s.u <= 0.0 {
                    return true;
                }
            }
            true
        };
        let (mut a, mut b) = (0.5 * shadow(r0), (1.5 * shadow(r0)).min(PI));
        for _ in 0..45 {
            let c = 0.5 * (a + b);
            if away(c) {
                b = c;
            } else {
                a = c;
            }
        }
        println!(
            "from {r0}: {:.5} degrees, by the formula {:.5}",
            a.to_degrees(),
            shadow(r0).to_degrees()
        );
        assert!((a / shadow(r0) - 1.0).abs() < 1e-5);
    }
}

#[test]
fn light_circles_at_three() {
    // Level at 3 it stays, a little above it leaves, a little below it falls in.
    for (r0, want) in [(3.0, 0), (3.001, 1), (2.999, -1)] {
        let mut s = ray::start(r0, 0.0, 1.0);
        let b = ray::one_over_b(r0, 1.0);
        let mut end = 0;
        for _ in 0..(6.0 * PI / 0.11) as usize {
            s = s.step(0.11, b);
            if s.u > 0.45 {
                end = -1;
                break;
            }
            if s.u < 0.05 {
                end = 1;
                break;
            }
        }
        assert_eq!(end, want, "{r0}: u = {}", s.u);
        if want == 0 {
            println!("after 3 turns at r = {:.12}", 1.0 / s.u);
            assert!((1.0 / s.u - 3.0).abs() < 1e-6);
        }
    }
}

/// Gralla, Holz and Wald 2019 (arXiv:1906.00873), a disc seen from straight
/// above: light with b from 5.02 to 6.17 meets it twice or more, from 5.19 to
/// 5.23 three times or more.
#[test]
fn later_images_lie_where_they_should() {
    let find = |mut a: f64, mut b: f64, by: f64| {
        // From a, that turns far enough, to b, that does not.
        for _ in 0..40 {
            let c = 0.5 * (a + b);
            if from_far(c, 0.25).0 > by {
                a = c;
            } else {
                b = c;
            }
        }
        a
    };
    let ends = |by: f64| {
        [
            find(CRITICAL - 1e-9, 4.0, by),
            find(CRITICAL + 1e-9, 9.0, by),
        ]
    };
    let (two, three) = (ends(1.5 * PI), ends(2.5 * PI));
    println!("two times or more for b in {two:.4?}, three for {three:.4?}");
    for (got, want) in [
        (two[0], 5.02),
        (two[1], 6.17),
        (three[0], 5.19),
        (three[1], 5.23),
    ] {
        assert!((got - want).abs() < 0.006, "{got} for {want}");
    }
}

/// The orbit of light in three dimensions, by its own equation in another form
/// and with another method: x'' = -3 L² x / r⁵, with time.
struct Straight {
    x: DVec3,
    v: DVec3,
    t: f64,
}

impl Straight {
    /// From an eye at (r0, 0, 0), at `psi` from the way in, towards y. Scaled so
    /// that its energy is 1.
    fn new(r0: f64, psi: f64) -> Self {
        let f = 1.0 - 2.0 / r0;
        Self {
            x: DVec3::X * r0,
            v: DVec3::new(-psi.cos(), psi.sin() / f.sqrt(), 0.0),
            t: 0.0,
        }
    }

    fn step(&mut self, h: f64) {
        let l2 = self.x.cross(self.v).length_squared();
        let slope = |x: DVec3, v: DVec3| {
            let r = x.length();
            (v, x * (-3.0 * l2 / r.powi(5)), 1.0 / (1.0 - 2.0 / r))
        };
        // Runge and Kutta, fourth order.
        let (x, v) = (self.x, self.v);
        let a = slope(x, v);
        let b = slope(x + a.0 * (h / 2.0), v + a.1 * (h / 2.0));
        let c = slope(x + b.0 * (h / 2.0), v + b.1 * (h / 2.0));
        let d = slope(x + c.0 * h, v + c.1 * h);
        self.x += (a.0 + (b.0 + c.0) * 2.0 + d.0) * (h / 6.0);
        self.v += (a.1 + (b.1 + c.1) * 2.0 + d.1) * (h / 6.0);
        self.t += (a.2 + (b.2 + c.2) * 2.0 + d.2) * (h / 6.0);
    }
}

/// The table that places stars and pieces: rays sent out where it says reach the
/// place it says, at the time it says.
#[test]
fn the_table_finds_places_and_times() {
    let pixel = 2.0 * 0.344_327_6 / 1080.0;
    let mut off: [Vec<f64>; 3] = Default::default();
    let mut times = vec![];
    for r0 in [3.2, 9.0, 36.0, 400.0] {
        let begun = std::time::Instant::now();
        let table = table(r0);
        let took = begun.elapsed().as_secs_f64() * 1e3;
        println!("the table for {r0} took {took:.1} ms");
        for place in 0..300 {
            let share = |k: i32| shape::hash(place, k, 17) as f64;
            let r = 2.4 * (60f64 / 2.4).powf(share(1));
            let theta = PI * (0.03 + 0.94 * share(2));
            let order = place as usize % 3;
            let phi = [theta, 2.0 * PI - theta, 2.0 * PI + theta][order];
            if order == 0 && (r / r0 - 1.0).abs() < 0.3 && theta < 0.3 {
                continue;
            }
            // As the shader reads it.
            let x = phi / WHOLE * (ANGLES - 1) as f64;
            let y = (2.0 / r).sqrt() * (RADII - 1) as f64;
            let (i, j) = (x as usize, y as usize);
            let (s, t) = ((x - i as f64) as f32, (y - j as f64) as f32);
            let one = |i: usize, j: usize| table[j * ANGLES + i];
            let low = one(i, j).lerp(one(i + 1, j), s);
            let c = low.lerp(one(i, j + 1).lerp(one(i + 1, j + 1), s), t);
            let psi = c.x as f64 + straight(r0, phi, 1.0 / r);
            let mut ray = Straight::new(r0, psi);
            let mut turned = 0.0;
            // Where it is when it has turned as far as is meant.
            let miss = loop {
                let (at, time) = (ray.x, ray.t);
                ray.step(0.004 * at.length());
                let by = at.angle_between(ray.x);
                if turned + by >= phi {
                    let part = (phi - turned) / by;
                    let here = at.length() + (ray.x.length() - at.length()) * part;
                    let when = time + (ray.t - time) * part;
                    if order == 0 {
                        let late = when - ray::tortoise(r0);
                        times.push((late - c.w as f64).abs());
                    }
                    break (here - r).abs();
                }
                turned += by;
                if ray.x.length() < 2.001 || ray.x.length() > 1e5 {
                    break f64::MAX;
                }
            };
            // As an angle for the eye.
            off[order].push(miss / (c.z.abs() as f64 * r * r) / pixel);
        }
    }
    times.sort_by(f64::total_cmp);
    let half_and_most = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() - 1])
    };
    let late = half_and_most(&mut times);
    println!("time of the first image off by {late:.4?} (half of them, most)");
    let images = off.map(|mut v| half_and_most(&mut v));
    println!("images off by, in pixels at 1080 lines: {images:.4?}");
    assert!(images.iter().all(|i| i.0 < 0.1 && i.1 < 1.5));
    assert!(late.1 < 0.5);
}

/// How much more light comes from a place in the sky than without the hole, by the
/// table. `sin` is that of the angle between the place and the eye at the hole.
fn more_light(r0: f32, lean: f32, sin: f32, du: f32) -> f32 {
    lean.abs() * (1.0 - 2.0 / r0).sqrt() / (r0 * sin * du.abs()).max(1e-9)
}

/// How bright a star is: the angle it fills with the hole over that without,
/// from rays that start a little apart, against what the shader makes of the table.
#[test]
fn stars_are_as_bright_as_their_rays_are_close() {
    // How far light from an eye turns until it is infinitely far away.
    let end = |r0: f64, psi: f64| {
        let (sin, cos) = psi.sin_cos();
        let b = ray::one_over_b(r0, sin);
        let (mut s, mut phi) = (ray::start(r0, cos, sin), 0.0);
        loop {
            let h = 0.1 * ray::stride(s.w);
            let n = s.step(h, b);
            if n.u <= 0.0 {
                let part = s.to_far().min(h);
                let n = s.step(part, b);
                return phi + part + n.u / -n.w;
            }
            phi += h;
            s = n;
        }
    };
    let mut off = vec![];
    for r0 in [3.2, 12.0, 60.0] {
        let table = table(r0);
        for k in 0..200 {
            // Straight, the other way round, and once around it all.
            let turn = PI * (0.05 + 2.9 * (k as f64 + 0.5) / 200.0);
            let sin = turn.sin().abs();
            if sin < 0.1 {
                continue;
            }
            let (mut a, mut b) = (shadow(r0) * (1.0 + 1e-12), PI - 1e-9);
            for _ in 0..60 {
                let c = 0.5 * (a + b);
                if end(r0, c) > turn {
                    a = c;
                } else {
                    b = c;
                }
            }
            let near = 1e-4 * (a - shadow(r0));
            let slope = (end(r0, a + near) - end(r0, a - near)) / (2.0 * near);
            let want = a.sin() / (sin * slope.abs());
            let x = turn / WHOLE * (ANGLES - 1) as f64;
            let c = table[x as usize].lerp(table[x as usize + 1], x.fract() as f32);
            let got = more_light(r0 as f32, c.y, sin as f32, c.z) as f64;
            off.push((got / want - 1.0).abs());
        }
    }
    off.sort_by(f64::total_cmp);
    let (half, most) = (off[off.len() / 2], off[off.len() - 1]);
    println!(
        "{} stars: brightness off by {half:.5} (half), {most:.4} (most)",
        off.len()
    );
    assert!(half < 0.003 && most < 0.05);
}

/// Reads a buffer of the card back.
fn read(ctx: &cosmos_gpu::GpuContext, buffer: &wgpu::Buffer) -> Vec<f32> {
    let (device, queue) = (&ctx.device, &ctx.queue);
    let to = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: buffer.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(buffer, 0, &to, 0, buffer.size());
    queue.submit([enc.finish()]);
    to.slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = to.slice(..).get_mapped_range().expect("mapped");
    let (all, _) = data.as_chunks::<4>();
    all.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

/// As `place` in `fall.rs`.
fn place(i: u32) -> DVec3 {
    let h = |k: i32| shape::hash(i as i32, k, 911) as f64;
    let z = 2.0 * h(1) - 1.0;
    let a = std::f64::consts::TAU * h(2);
    let s = (1.0 - z * z).max(0.0).sqrt();
    let x = h(3);
    let r = 0.78 * x.powf(0.42) * (1.0 + 0.28 * x * x * x * x);
    DVec3::new(s * a.cos(), s * a.sin(), z) * r
}

/// A picture of the card as bytes, four a pixel.
fn picture(ctx: &cosmos_gpu::GpuContext, hole: &mut Hole, seen: &Seen, lines: u32) -> Vec<u8> {
    let (device, queue) = (&ctx.device, &ctx.queue);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: lines,
            height: lines,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let size = (lines, lines);
    let mut enc = device.create_command_encoder(&Default::default());
    hole.look(device, queue, &mut enc, seen, None, size, (0, 1));
    let view = texture.create_view(&Default::default());
    hole.develop(device, queue, &mut enc, &view, size, 1.0);
    let shot = crate::bench::encode_capture(device, &mut enc, &texture);
    queue.submit([enc.finish()]);
    shot.buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = shot.buffer.slice(..).get_mapped_range().expect("mapped");
    data.chunks(shot.row as usize)
        .flat_map(|row| &row[..4 * lines as usize])
        .copied()
        .collect()
}

/// The light of the screen that a byte of a picture stands for, and back.
fn linear(b: u8) -> f64 {
    let s = f64::from(b) / 255.0;
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn screen(l: f64) -> f64 {
    255.0 * (1.055 * l.powf(1.0 / 2.4) - 0.055)
}

/// The camera of the accurate look changes a picture as its curve says, and nothing
/// of the light before it. The colour stays until it fills up.
#[test]
fn the_camera_only_changes_the_finished_picture() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    // Far below white twice the light is 2^1.5 times as bright, in the same colour.
    let faint = DVec3::new(0.5, 0.6, 1.0) * 1e-5 / OPEN;
    let (one, two) = (camera(faint), camera(2.0 * faint));
    assert!((two / one - 2f64.powf(HARD)).abs().max_element() < 1e-4);
    assert!((one / one.z - faint / faint.z).abs().max_element() < 1e-4);
    assert!(camera(DVec3::new(0.5, 0.6, 1.0)).min_element() > 0.97);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut hole = Hole::new(&ctx.device, &ctx.queue, format, 512);
    let glare = std::mem::replace(&mut hole.glare.1, 0.0);
    let lines = 600u32;
    let mut seen = Seen::at(36.0, 7.0, 200.0);
    (seen.accurate, seen.tan, seen.sky) = (true, 0.344, 0.0);
    seen.white = 1.3 * hole.disc.meter(&seen, 1.0);
    let bare = picture(ctx, &mut hole, &seen, lines);
    let light = hole.probe(&ctx.device, &ctx.queue, (lines, lines));
    seen.camera = true;
    let film = picture(ctx, &mut hole, &seen, lines);
    assert!(light == hole.probe(&ctx.device, &ctx.queue, (lines, lines)));
    hole.glare.1 = glare;
    let glares = picture(ctx, &mut hole, &seen, lines);
    assert!(light == hole.probe(&ctx.device, &ctx.queue, (lines, lines)));
    seen.camera = false;
    assert!(bare == picture(ctx, &mut hole, &seen, lines));
    let (mut off, mut lost) = (Vec::new(), Vec::new());
    for ((b, f), g) in bare.chunks(4).zip(film.chunks(4)).zip(glares.chunks(4)) {
        if b[..3].iter().any(|c| *c < 60) {
            continue;
        }
        let c = camera(DVec3::new(linear(b[0]), linear(b[1]), linear(b[2])));
        for (k, c) in c.to_array().into_iter().enumerate() {
            off.push((f64::from(f[k]) - screen(c)).abs());
            lost.push(f64::from(f[k]) - f64::from(g[k]));
        }
    }
    off.sort_by(f64::total_cmp);
    lost.sort_by(f64::total_cmp);
    let (half, most) = (off[off.len() / 2], off[off.len() * 95 / 100]);
    println!(
        "{} colours, off from the curve by {half:.1} (half), {most:.1} (95%) of 255; the glare \
         takes {:.1} from half of them",
        off.len(),
        lost[lost.len() / 2]
    );
    assert!(
        off.len() > 100_000 && half < 1.0 && most < 2.5,
        "{half} {most}"
    );
}

/// The glare lays the veil over the picture that Stiles and Holladay measured in the
/// eye: 10 E / t^2 for a light of E lux at an angle of t degrees. Here for the disc
/// seen from so far that it is a dot, from 2.6 to 8.7 degrees.
#[test]
fn the_glare_falls_with_the_square_of_the_angle() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut hole = Hole::new(&ctx.device, &ctx.queue, format, 512);
    hole.disc.rough = 0.0;
    let lines = 900u32;
    let mut seen = Seen::at(1600.0, 80.0, 200.0);
    (seen.accurate, seen.tan, seen.sky) = (true, 0.344, 0.0);
    let brightest = hole.disc.meter(&seen, 1.0);
    let brightest = brightest.max(hole.disc.meter(&Seen { tan: 0.01, ..seen }, 1.0));
    // The dot itself, as bright as it is.
    seen.white = 1.3 * brightest;
    let dot = picture(ctx, &mut hole, &seen, lines);
    let sum: f64 = dot.chunks(4).map(|c| linear(c[1])).sum();
    // The veil, with so much more light that it is seen.
    let more = 40.0;
    (seen.white, seen.camera) = (seen.white / more, true);
    let veiled = picture(ctx, &mut hole, &seen, lines);
    let middle = f64::from(lines) / 2.0;
    let angle = |pixels: f64| (pixels / middle * seen.tan).atan().to_degrees();
    // A pixel in the middle, in square radians.
    let pixel = (seen.tan / middle).powi(2);
    for far in [60.0, 80.0, 100.0, 125.0, 150.0, 200.0] {
        let (mut all, mut n) = (0.0, 0);
        for k in 0..360 {
            let (s, c) = f64::from(k).to_radians().sin_cos();
            let (x, y) = ((middle + far * c) as u32, (middle + far * s) as u32);
            let at = 4 * (y * lines + x) as usize;
            let c = [0, 1, 2].map(|i| -(1.0 - linear(veiled[at + i])).ln());
            // Back through the curve.
            let bright = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            let bright = bright.powf(1.0 / HARD);
            all += c[1] / bright.powf(HARD - 1.0) / OPEN;
            n += 1;
        }
        let found = all / f64::from(n);
        let known = 10.0 * sum * more * pixel / angle(far).powi(2);
        println!(
            "{:.2} degrees: {:.2e} of white, by the formula {known:.2e}",
            angle(far),
            found
        );
        let off = (found / known).ln().abs();
        assert!(off < 0.2, "off by a factor of {:.2}", off.exp());
    }
}

/// The near edge of the disc lies in front of its own lower image. Where the edge
/// fades there must be that image behind it, and no dark line (EXP-060, run 3).
#[test]
fn no_dark_line_where_the_disc_covers_itself() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut hole = Hole::new(&ctx.device, &ctx.queue, format, 512);
    hole.disc.rough = 0.0;
    let lines = 1200u32;
    for a in [0.0, 0.6, 0.998] {
        hole.disc.spin.a = a;
        let mut seen = Seen::at(36.0, 7.0, 200.0);
        (seen.accurate, seen.tan, seen.sky) = (true, 0.344, 0.0);
        // Nothing may be white: then no line would show.
        seen.white = 1.3 * hole.disc.meter(&seen, 1.0);
        let all = picture(ctx, &mut hole, &seen, lines);
        let green = |x: u32, y: u32| all[(4 * (y * lines + x) + 1) as usize] as i32;
        let (mut worst, mut crossed) = (0, 0);
        for x in lines / 2 - 60..lines / 2 + 60 {
            // Down from the middle: the near side, its edge, the lower image, the sky.
            let bottom = (lines / 2..lines).rev().find(|y| green(x, *y) > 60);
            let bottom = bottom.expect("a disc");
            for y in lines / 2 + 100..bottom - 6 {
                let beside = green(x, y - 4).min(green(x, y + 4));
                assert!(beside < 250, "too bright to see a line");
                if beside > 60 {
                    worst = worst.max(beside - green(x, y));
                    crossed += 1;
                }
            }
        }
        println!("spin {a}: at most {worst} of 255 darker than above and below, {crossed} places");
        assert!(crossed > 1000 && worst < 12, "spin {a}: {worst}, {crossed}");
    }
}

/// Up close, holes in the movie look's disc fade at their edges. When its map had 8
/// bits, the thinnest gas that it could hold hid half of what is behind it, and next to
/// that was none: places as if cut out with scissors.
#[test]
fn holes_in_the_disc_have_soft_edges() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut hole = Hole::new(&ctx.device, &ctx.queue, format, 4096);
    hole.disc.spin.a = 0.6;
    let mut seen = Seen::at(9.0, 35.0, 200.0);
    let turn = glam::DQuat::from_axis_angle(seen.right, -35f64.to_radians());
    seen.up = turn * seen.up;
    let lines = 1600u32;
    (seen.tan, seen.time) = (25f64.to_radians().tan() * 16.0 / 9.0, 400.0);
    let all = picture(ctx, &mut hole, &seen, lines);
    let green = |x: u32, y: u32| all[(4 * (y * lines + x) + 1) as usize] as i32;
    // On the disc, below the shadow and its edge.
    let (mut most, mut lit) = (0, 0);
    for y in 590..1230 {
        for x in 60..1300 {
            let own = green(x, y);
            most = most.max((own - green(x + 1, y)).abs());
            most = most.max((own - green(x, y + 1)).abs());
            lit += u32::from(own > 60);
        }
    }
    println!("at most {most} of 255 from pixel to pixel, {lit} pixels lit");
    assert!(lit > 500_000 && most < 60, "{most}, {lit}");
}

/// What the card draws, measured in the picture: how large the shadow is, and
/// where the disc's first, second and third image lie, seen from straight above.
#[test]
fn a_picture_measures_as_it_should() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut hole = Hole::new(&ctx.device, &ctx.queue, format, 512);
    hole.glare.0 = 0.0;
    let lines = 1200u32;
    let half = lines as f64 / 2.0;
    for r0 in [4.0, 12.0, 60.0, 500.0] {
        // Nothing but a bright sky.
        hole.disc.dense = 0.0;
        hole.disc.mist = 0.0;
        let mut seen = Seen::at(r0, 90.0, 0.0);
        seen.tan = 2.2 * shadow(r0).tan().abs();
        if r0 < 5.0 {
            seen.tan = 3.0;
        }
        seen.sky = 1e4;
        // With more rays at the edge a pixel that is half black would count as bright.
        seen.more = 0;
        let all = picture(ctx, &mut hole, &seen, lines);
        let dark = all.as_chunks::<4>().0.iter().filter(|p| p[1] < 40).count();
        let got = (dark as f64 / PI).sqrt();
        let want = shadow(r0).tan() / seen.tan * half;
        println!("from {r0}: the shadow has a radius of {got:.2} pixels, by the formula {want:.2}");
        assert!((got - want).abs() < 0.8, "{got} {want}");
    }
    // The disc alone, even and thin, in its own light.
    let r0 = 500.0;
    let (inner, outer) = (6.0, 20.0);
    hole.disc = Disc {
        outer,
        dense: 30.0,
        rough: 0.0,
        mist: 0.0,
        cools: 1.0,
        kelvin: 9000.0,
        ..Disc::default()
    };
    let mut seen = Seen::at(r0, 90.0, 0.0);
    seen.tan = 14.0 / r0;
    (seen.sky, seen.shift, seen.exposure) = (0.0, 0.0, 20.0);
    seen.more = 0;
    let all = picture(ctx, &mut hole, &seen, lines);
    // Where a ray meets the disc after a quarter, three and five quarters of a
    // turn: at which radii of the picture is that between its edges?
    let meets = |pixels: f64, turn: f64| {
        let psi = (pixels / half * seen.tan).atan();
        let (sin, cos) = psi.sin_cos();
        let b = ray::one_over_b(r0, sin);
        let mut s = ray::start(r0, cos, sin);
        let mut left = turn;
        while left > 1e-12 {
            let h = left.min(0.1 * ray::stride(s.w));
            s = s.step(h, b);
            left -= h;
            if !(0.0..0.5).contains(&s.u) {
                return None;
            }
        }
        Some(1.0 / s.u)
    };
    let lit = |pixels: f64| {
        // The disc fades at both edges, so that these are left out of it.
        let on = |r: Option<f64>, a: f64, b: f64| r.is_some_and(|r| r > a && r < b);
        let r = [0.5, 1.5, 2.5].map(|t| meets(pixels, t * PI));
        let sure = r.iter().any(|r| on(*r, 1.10 * inner, 0.60 * outer));
        let maybe = r.iter().any(|r| on(*r, 0.98 * inner, 1.02 * outer));
        (sure, maybe)
    };
    let row = lines / 2;
    let (mut wrong, mut seen_twice) = (vec![], 0);
    for x in lines / 2..lines {
        let i = 4 * (row * lines + x) as usize;
        let pixels = ((x as f64 + 0.5 - half).powi(2) + 0.25).sqrt();
        let bright = all[i + 1] > 60;
        let (sure, maybe) = lit(pixels);
        if sure && meets(pixels, 1.5 * PI).is_some_and(|r| r < 0.6 * outer) {
            seen_twice += 1;
        }
        if (sure && !bright) || (!maybe && bright) {
            wrong.push(x);
        }
    }
    let b = |pixels: f64| pixels / half * seen.tan * r0;
    println!(
        "{} of {} pixels wrong {wrong:?}, {seen_twice} of the second image; a pixel is {:.3} in b",
        wrong.len(),
        lines / 2,
        b(1.0)
    );
    assert!(seen_twice > 3);
    assert!(wrong.len() <= 3, "{wrong:?}");
}

/// Some number from 0 to 1.
fn chance(k: i32, j: i32) -> f64 {
    f64::from(shape::hash(k, j, 29))
}

/// Something that moves near a hole, for the shared equations and for the
/// reference: place and momentum over its mass.
fn mover(k: i32) -> (Spin, Eye, State) {
    let spin = Spin {
        a: [0.0, 0.5, 0.95][k as usize % 3],
    };
    let (z, p) = (1.8 * chance(k, 1) - 0.9, 6.0 * chance(k, 2));
    let s = (1.0 - z * z).sqrt();
    let n = DVec3::new(s * p.cos(), s * p.sin(), z);
    let speed = DVec3::new(chance(k, 3), chance(k, 4), chance(k, 5)) * 0.6 - DVec3::splat(0.3);
    let r = 8.0 + 30.0 * chance(k, 6);
    let eye = Eye::new(
        spin,
        r,
        n,
        DVec3::X,
        DVec3::Y,
        DVec3::new(speed.x, speed.y, speed.z),
    );
    let g = Kerr { a: spin.a }.metric([eye.x.x, eye.x.y, eye.x.z]);
    let p: [f64; 4] = std::array::from_fn(|i| (0..4).map(|j| g[i][j] * eye.legs[0][j]).sum());
    let x = eye.x;
    (spin, eye, [0.0, x.x, x.y, x.z, p[0], p[1], p[2], p[3]])
}

/// Matter on Kerr's orbits: by the shared equations in f64 and as the card has them,
/// against the reference, at the same time far away.
#[test]
fn matter_falls_as_the_reference_says() {
    let (mut fine, mut card) = (0f64, vec![]);
    let mut caught = 0;
    for k in 0..60 {
        let (spin, eye, start) = mover(k);
        let kerr = Kerr { a: spin.a };
        let (u, w, n, m, e) = eye.falling();
        let hole = fall::shared(spin);
        let mut own = double::matter::Fall { u, w, n, m, e };
        let mut single = single::matter::Fall {
            u: u as f32,
            w: w as f32,
            n: n.as_vec3(),
            m: m.as_vec3(),
            e: e as f32,
        };
        let small = single::kerr::Spin {
            a: hole.a as f32,
            rim: hole.rim as f32,
            under: hole.under as f32,
        };
        let time = 40.0 + 200.0 * chance(k, 7);
        let (mut left, mut in_hole) = (time, false);
        // A step may end a bit late. Then the next one goes back.
        while left.abs() > 1e-9 && !in_hole {
            (own, left) = own.step(&hole, left, 0.02);
            in_hole = own.u * hole.rim > 0.9;
        }
        if in_hole {
            caught += 1;
            continue;
        }
        let mut left = time as f32;
        while left.abs() > 1e-4 {
            (single, left) = single.step(&small, left, 0.09);
        }
        // The reference counts its time by Kerr and Schild.
        let clock = |s: &State| s[0] - kerr.twist(kerr.radius([s[1], s[2], s[3]])).1;
        let first = clock(&start);
        let (end, _) = kerr.follow(start, 0.1, 1e-12, |s| Stop::At(clock(s) - first - time));
        let (r, n) = spin.at(DVec3::new(end[1], end[2], end[3]));
        let turn = glam::DQuat::from_rotation_z(-kerr.twist(r).0);
        let want = turn * n * r;
        fine = fine.max(want.distance(own.at()));
        card.push(want.distance(single.at().as_dvec3()));
    }
    card.sort_by(f64::total_cmp);
    let (half, most) = (card[card.len() / 2], card[card.len() - 1]);
    println!(
        "{} fell, {caught} caught: off by at most {fine:.1e} in f64, as on the card by {half:.1e} \
         (half), {most:.1e} (most)",
        card.len()
    );
    assert!(fine < 2e-4 && half < 2e-3 && most < 0.1);
}

/// What is known about orbits: which circles stay, how much angular momentum it
/// takes to get away, and how far an oval turns.
#[test]
fn orbits_are_the_known_ones() {
    use super::double::matter::Fall;
    for a in [0.0, 0.6, 0.95] {
        let spin = Spin { a };
        let hole = fall::shared(spin);
        for way in [1.0, -1.0] {
            // Circles just outside of the last stable one stay when they are pushed,
            // and just inside of it they fall in.
            let last = spin.last_stable(way);
            for (r, stays) in [(1.04 * last, true), (0.96 * last, false)] {
                let kerr = Kerr { a };
                let (_, e, l, _) = kerr.circle(r, way);
                let mut own = Fall {
                    u: 1.0 / r,
                    w: 1e-5,
                    n: DVec3::X,
                    m: DVec3::Y * l,
                    e,
                };
                let (mut least, mut left) = (r, 9000.0);
                while left > 1e-6 && own.u * hole.rim < 0.95 {
                    (own, left) = own.step(&hole, left, 0.03);
                    least = least.min(1.0 / own.u);
                }
                assert_eq!(least > 0.85 * r, stays, "{a} {way} {r}: {least}");
            }
            // From far away, in the plane of the disc.
            let turn = match way > 0.0 {
                true => glam::DQuat::IDENTITY,
                false => glam::DQuat::from_rotation_x(PI),
            };
            let got = fall::Thrown::past(spin, 1e5, 1.0, turn);
            let (_, _, n, m, _) = {
                let s = got.start_after(0.0);
                (s.u, s.w, s.n, s.m, s.e)
            };
            let l = n.cross(m).length();
            let known = 2.0 * (1.0 + (1.0 - way * a).sqrt());
            println!("spin {a}, way {way}: {l:.5} is swallowed at the most, known {known:.5}");
            assert!((l / known - 1.0).abs() < 2e-3, "{a} {way}: {l}");
        }
    }
    // Ovals without spin, from `a` to `b`, against an integral on paper.
    for (a, b) in [(9.0, 30.0), (7.0, 40.0), (20.0, 60.0f64)] {
        let (u1, u2) = (1.0 / b, 1.0 / a);
        // The three places where du/dphi is 0 sum up to 1/2.
        let u3 = 0.5 - u1 - u2;
        let n = 20_000;
        let whole: f64 = (0..n)
            .map(|k| {
                let t = PI * ((k as f64 + 0.5) / n as f64 - 0.5);
                let u = 0.5 * (u1 + u2) + 0.5 * (u2 - u1) * t.sin();
                2.0 * PI / n as f64 / (2.0 * (u3 - u)).sqrt()
            })
            .sum();
        let l2 = 1.0 / (u1 * u2 + u2 * u3 + u1 * u3);
        let mut own = Fall {
            u: u2,
            w: 0.0,
            n: DVec3::X,
            m: DVec3::Y * l2.sqrt(),
            e: ((1.0 - 2.0 * u2) * (1.0 + l2 * u2 * u2)).sqrt(),
        };
        let hole = fall::shared(Spin { a: 0.0 });
        let (mut turned, mut out) = (0.0, true);
        let got = loop {
            let before = own;
            (own, _) = own.step(&hole, 1e9, 0.01);
            let by = before.n.cross(own.n).length().asin();
            if !out && own.w < 0.0 {
                break turned + by * before.w / (before.w - own.w);
            }
            out = own.w <= 0.0 && out || own.w < 0.0;
            turned += by;
        };
        let degrees = |x: f64| (x - 2.0 * PI).to_degrees();
        println!(
            "an oval from {a} to {b} turns by {:.3} degrees, on paper {:.3}",
            degrees(got),
            degrees(whole)
        );
        assert!((got - whole).abs() < 1e-3);
    }
}

/// The shift of light from something that falls: the product of its four-speed with
/// the light's momentum in the reference's metric.
#[test]
fn the_shift_of_what_falls_is_that_of_four_vectors() {
    let mut most = 0f64;
    for k in 0..200 {
        let (spin, eye, start) = mover(k);
        let kerr = Kerr { a: spin.a };
        // Any light that comes to this very place, as an eye that hovers there has it.
        let (r, n) = eye.at();
        let to = DVec3::new(chance(k, 8), chance(k, 9), chance(k, 10)) - DVec3::splat(0.5);
        let still = Eye::new(spin, r, n, DVec3::X, DVec3::Y, DVec3::ZERO);
        let rows = still.rows();
        let d = to.normalize().extend(1.0);
        let row = |f: &eye::Four| f[0] * d.x + f[1] * d.y + f[2] * d.z + f[3];
        let m = DVec3::new(
            row(&rows.across[0]),
            row(&rows.across[1]),
            row(&rows.across[2]),
        );
        let (e, w) = (row(&rows.energy), row(&rows.inward));
        let hole = fall::shared(spin);
        let walk = double::kerr::Walk::new(&hole, e, rows.u, w, rows.n, m);
        let turn = glam::DQuat::from_rotation_z(-spin.tortoise(r).1);
        let (u, own_w, n, own_m, own_e) = eye.falling();
        let own = double::matter::Fall {
            u,
            w: own_w,
            n,
            m: own_m,
            e: own_e,
        };
        let got = own.sent(spin.a, &walk.ray, w, turn * m);
        // The same light as a vector, with the metric of the reference.
        let light: [f64; 4] = std::array::from_fn(|i| {
            still.legs[0][i]
                - d.x * still.legs[1][i]
                - d.y * still.legs[2][i]
                - d.z * still.legs[3][i]
        });
        let g = kerr.metric([start[1], start[2], start[3]]);
        let want: f64 = -(0..4)
            .flat_map(|i| (0..4).map(move |j| (i, j)))
            .map(|(i, j)| g[i][j] * light[i] * eye.legs[0][j])
            .sum::<f64>();
        most = most.max((got / want - 1.0).abs());
    }
    println!("the shift of 200 falling things: off by at most {most:.1e}");
    assert!(most < 1e-7);
}

/// Pieces of a star on the card: each is where the same piece is in f64 with far
/// shorter steps, and a ray that leaves the eye where the card shows the piece
/// meets it, at the time that the card says. For an eye that hovers and for one that
/// falls in beside the star.
#[test]
fn the_card_shows_each_piece_where_its_light_comes_from() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let (device, queue) = (&ctx.device, &ctx.queue);
    let mut hole = Hole::new(device, queue, wgpu::TextureFormat::Rgba8UnormSrgb, 512);
    for (a, falls) in [(0.0, false), (0.9, false), (0.0, true), (0.9, true)] {
        let spin = Spin { a };
        let turn = glam::DQuat::from_rotation_z(1.0) * glam::DQuat::from_rotation_x(0.7);
        let thrown = fall::Thrown::past(spin, 80.0, 1.02, turn);
        let stars = fall::Fall::new(device, queue, &hole, thrown, 4096);
        let from = if falls { 24.0 } else { 60.0 };
        let mut seen = Seen::at(from, 20.0, 40.0);
        let dt = 0.8;
        let mut now = 0.0;
        // As `HoleMode::move_on` does it.
        let mut eye = seen.body(spin);
        let far = 2.0 * spin.tortoise(from).0;
        for k in 0..420 {
            let mut gone = dt;
            if falls && k >= 280 {
                eye.fall(dt);
                let down = eye.time + eye.at().0 - from + far;
                let out = down - 2.0 * spin.tortoise(eye.at().0).0;
                gone = down - far - (now - 280.0 * dt);
                seen.time = now + gone;
                seen.body = Some((eye, [out, down].map(|t| t + 280.0 * dt)));
            }
            let mut enc = device.create_command_encoder(&Default::default());
            stars.go(device, queue, &mut enc, &mut hole, &seen, gone);
            queue.submit([enc.finish()]);
            now += gone;
        }
        let all = read(ctx, stars.buffer());
        let shared = fall::shared(spin);
        let eye = seen.body(spin);
        let rows = eye.rows();
        let r0 = eye.at().0;
        let clocks = match seen.body {
            Some((_, clocks)) => (clocks[0] - now, clocks[1] - now),
            None => (0.0, 2.0 * spin.tortoise(r0).0),
        };
        let pixel = 2.0 * seen.tan / 1080.0;
        let (mut off, mut miss, mut second) = (vec![], vec![], vec![]);
        let mut late = vec![];
        let (mut eaten, mut hidden) = (0, 0);
        for (i, p) in all.as_chunks::<40>().0.iter().enumerate() {
            let v = |k: usize| DVec3::new(p[k].into(), p[k + 1].into(), p[k + 2].into());
            if p[8] == 0.0 {
                eaten += 1;
                continue;
            }
            assert!(p[8] > 0.0, "the star still holds");
            let at = v(0) / f64::from(p[3]);
            // The same piece, as long as the card says it has gone.
            let mut own = thrown.start_after(0.0);
            let mut left = now - f64::from(p[9]);
            let mut held = true;
            while left.abs() > 1e-9 {
                (own, left) = own.step(&shared, left, 0.01);
                if held && 1.0 / own.u < thrown.torn {
                    held = false;
                    own = own.moved(&shared, place(i as u32) * thrown.radius);
                }
            }
            off.push(at.distance(own.at()));
            for (way, list) in [(0, &mut miss), (1, &mut second)] {
                if p[12 + 4 * way + 3] <= 0.0 {
                    hidden += usize::from(way == 0);
                    continue;
                }
                let d = v(12 + 4 * way).extend(1.0);
                let row = |f: &eye::Four| f[0] * d.x + f[1] * d.y + f[2] * d.z + f[3];
                let m = DVec3::from_array([0, 1, 2].map(|k| row(&rows.across[k])));
                let (e, w) = (row(&rows.energy), row(&rows.inward));
                let mut walk = double::kerr::Walk::new(&shared, e, rows.u, w, rows.n, m);
                walk.fine = 0.8;
                let home = spin.tortoise(r0).1;
                let after = 2.6 * way as f64;
                let pass = double::aim::pass(&shared, walk, at, home, clocks, 1e3, after);
                if way == 0 {
                    late.push((pass.when + f64::from(p[10])).abs());
                }
                // How large that is for the eye: over the way it changes with d.
                let spread = f64::from(p[12 + 4 * way + 3]).sqrt();
                list.push(pass.by.length() * spread / pixel);
            }
        }

        let half_and_most = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            (v[v.len() / 2], v[v.len() * 99 / 100])
        };
        let (off, miss) = (half_and_most(&mut off), half_and_most(&mut miss));
        let late = half_and_most(&mut late);
        let shown = second.len();
        let second = half_and_most(&mut second);
        println!(
            "spin {a}, eye at {r0:.1}: {eaten} eaten, {hidden} not found. Places off by \
             {off:.4?}, pictures by {miss:.3?} pixels, times by {late:.4?}, {shown} second \
             pictures by {second:.3?} (half, 99%)"
        );
        // From one picture to the next the light's way changes, and with it which moment
        // of the piece is due: that is made up for with the next picture.
        assert!(late.0 < dt && late.1 < dt, "{late:?}");
        assert!(shown > 4000 && second.1 < 3.0, "{shown}, {second:?}");
        assert!(off.0 < 0.03, "{off:?}");
        assert!(miss.0 < 0.5 && miss.1 < 3.0, "{miss:?}");
        assert!(hidden < 80, "{hidden}");
    }
}

/// The shader's rays against the reference, a small part of EXP-060.
#[test]
fn light_goes_as_the_reference_says() {
    let mut most = 0f64;
    let mut wrong = 0;
    for k in 0..300 {
        let a = [0.0, 0.7, 0.998][k as usize % 3];
        let (r, theta) = (5.0 + 60.0 * chance(k, 11), 0.2 + 2.7 * chance(k, 12));
        let (st, ct) = theta.sin_cos();
        let (n, east) = (DVec3::new(st, 0.0, ct), DVec3::Y);
        let eye = Eye::new(Spin { a }, r, n, east, n.cross(east), DVec3::ZERO);
        let wide = 16.0 / r;
        let d = DVec3::new(
            wide * (2.0 * chance(k, 13) - 1.0),
            wide * (2.0 * chance(k, 14) - 1.0),
            1.0,
        );
        let u = d.normalize();
        let disc = (eye.spin.last_circle(), 30.0);
        let kerr = Kerr { a };
        let start = kerr.seen(r, theta, 0.0, [-u.z, -u.y, u.x], [0.0; 3]);
        let (want, _) = kerr.trace(start, Some(disc), 1e-11);
        match (want, walk_single(&eye, Some(disc), [0.0; 2], d, 1.0)) {
            (Origin::Disc { r, energy, .. }, Came::Disc { r: r2, shift, .. }) => {
                most = most
                    .max((r2 / r - 1.0).abs())
                    .max((shift * energy - 1.0).abs());
            }
            (Origin::Sky(v), Came::Sky(w, _)) => {
                most = most.max(DVec3::from_array(v).distance(w));
            }
            (Origin::Hole, Came::Hole) => {}
            _ => wrong += 1,
        }
    }
    println!("300 rays: {wrong} end elsewhere, the others are off by at most {most:.1e}");
    assert!(wrong == 0 && most < 1e-3);
}

/// A wide disc has no torn edge: a ray may meet it in its very last step, which goes
/// from a small 1/r to 0 at once. Seen from near the hole, from above and below it.
#[test]
fn a_wide_disc_is_met_in_the_last_step_too() {
    for outer in [70.0, 200.0, 2000.0] {
        let (mut wrong, mut met, mut most) = (vec![], 0, 0f64);
        for k in 0..900 {
            let a = [0.0, 0.7, 0.998][k as usize % 3];
            let r = 3.0 + 27.0 * chance(k, 21);
            let theta = 0.2 + 2.7 * chance(k, 22);
            let (st, ct) = theta.sin_cos();
            let (n, east) = (DVec3::new(st, 0.0, ct), DVec3::Y);
            let eye = Eye::new(Spin { a }, r, n, east, n.cross(east), DVec3::ZERO);
            let d = DVec3::new(
                6.0 * chance(k, 23) - 3.0,
                6.0 * chance(k, 24) - 3.0,
                if k % 4 == 0 { -1.0 } else { 1.0 },
            );
            let u = d.normalize();
            let disc = (eye.spin.last_circle(), outer);
            let kerr = Kerr { a };
            let start = kerr.seen(r, theta, 0.0, [-u.z, -u.y, u.x], [0.0; 3]);
            let (want, _) = kerr.trace(start, Some(disc), 1e-11);
            let got = walk_single(&eye, Some(disc), [0.0; 2], d, FINE);
            match (want, got) {
                (Origin::Disc { r, energy, .. }, Came::Disc { r: r2, shift, .. }) => {
                    met += u32::from(r > 25.0);
                    most = most
                        .max((r2 / r - 1.0).abs())
                        .max((shift * energy - 1.0).abs());
                }
                (Origin::Sky(_), Came::Sky(..)) | (Origin::Hole, Came::Hole) => {}
                _ => wrong.push(k),
            }
        }
        println!(
            "to {outer}: {met} rays meet it beyond 25, {} of 900 end elsewhere, off by {most:.1e}",
            wrong.len()
        );
        assert!(met > 40 && wrong.is_empty(), "{outer}: {wrong:?}");
        assert!(most < 5e-3, "{outer}: {most}");
    }
}

/// The same in the card's picture: exposed for the stars, all of the disc that glows is
/// white, so each pixel says whether its ray met it.
#[test]
fn a_wide_disc_is_whole_in_the_picture() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut hole = Hole::new(&ctx.device, &ctx.queue, format, 512);
    (hole.disc.rough, hole.disc.outer) = (0.0, 200.0);
    let lines = 720u32;
    for r in [24.0, 8.0] {
        let mut seen = Seen::at(r, 10.0, 200.0);
        (seen.accurate, seen.camera, seen.sky) = (true, false, 0.0);
        (seen.tan, seen.white) = (0.8, 0.02);
        let all = picture(ctx, &mut hole, &seen, lines);
        let lit = |x: u32, y: u32| all[(4 * (y * lines + x) + 1) as usize] > 128;
        let eye = seen.body(hole.disc.spin);
        let (inner, outer) = (hole.disc.inner(), hole.disc.outer);
        // Does the ray meet the disc? Its innermost rim gives no heat and is dark.
        let on = |x: f64, y: f64| {
            let to = |v: f64| (2.0 * v / lines as f64 - 1.0) * seen.tan;
            let d = DVec3::new(to(x), -to(y), 1.0);
            match walk_double(&eye, Some((inner, outer)), [0.0; 2], d, 0.2) {
                Came::Disc { r, .. } if r < 1.05 * inner => None,
                came => Some(matches!(came, Came::Disc { .. })),
            }
        };
        // Pixels on the disc and beside it, and which of them show something else.
        let (mut met, mut torn, mut beside, mut line) = (0, vec![], 0, 0);
        for y in (4..lines - 4).step_by(5) {
            for x in (4..lines - 4).step_by(5) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let own = on(px, py);
                // Not at an edge: there no single ray says what a pixel shows.
                let near = [(1.0, 0.0), (0.0, 1.0), (0.7, 0.7), (0.7, -0.7)];
                let alike = |(a, b): &(f64, f64)| {
                    let mut all = [-2.0, -1.0, 1.0, 2.0].iter();
                    all.all(|k| on(px + k * a, py + k * b) == own)
                };
                if own.is_none() || !near.iter().all(alike) {
                    continue;
                }
                if own == Some(true) {
                    met += 1;
                    if !lit(x, y) {
                        torn.push((x, y));
                    }
                } else {
                    beside += 1;
                    line += u32::from(lit(x, y));
                }
            }
        }
        let n = torn.len();
        println!("from {r}: {n} of {met} pixels torn, {line} of {beside} beside it lit");
        assert!(met > 1000 && beside > 1000);
        assert!(torn.is_empty(), "from {r}: {torn:?}");
        // The line of light around the shadow is thinner than what is looked at here.
        assert!(line * 200 < beside, "from {r}: {line} of {beside}");
    }
}

/// Colours of heat: the white of a screen, the Sun's brightness, and the bluest blue.
#[test]
fn heat_has_its_known_colours() {
    let at = |kelvin: f64| {
        let xyz = light::black_body_xyz(kelvin);
        let sum = xyz.x + xyz.y + xyz.z;
        (xyz.x / sum, xyz.y / sum)
    };
    // CIE 015: illuminant A is a black body of 2,856 K.
    let (x, y) = at(2855.5);
    println!("2,856 K: {x:.4} {y:.4}");
    assert!((x - 0.4476).abs() < 2e-4 && (y - 0.4074).abs() < 2e-4);
    // The end of the line of black bodies (0.2399, 0.2340).
    let (x, y) = at(1e9);
    println!("no end of heat: {x:.4} {y:.4}");
    assert!((x - 0.2399).abs() < 3e-4 && (y - 0.2340).abs() < 3e-4);
    // The Sun: 5,772 K, and 6.8e-5 of a sphere's unit in our sky.
    let lux = light::brightness(5772.0) * 6.794e-5;
    println!("a black body like the Sun gives {lux:.0} lux");
    assert!((1.2e5..1.4e5).contains(&lux));
}

/// Down to where a fall ends the shader's rays (in f32, in 400 steps) see what rays in
/// f64 with shorter steps see. The blue shards of a long fall were not theirs: the eye
/// had jumped over the inner horizon.
#[test]
fn rays_hold_to_the_end_of_a_fall() {
    for a in [0.0, 0.3, 0.6, 0.998] {
        let spin = Spin { a };
        let mut eye = Seen::at(24.0, 7.0, 200.0).body(spin);
        assert!(eye.sink(1e6));
        let disc = Some((spin.last_circle(), 23.5));
        let (mut lit, mut other, mut far) = (0, 0, 0);
        let n = 40;
        for k in 0..2 * n * n {
            let z = 1.0 - (2 * (k / (2 * n)) + 1) as f64 / n as f64;
            let (sin, cos) = (PI * (k % (2 * n)) as f64 / n as f64).sin_cos();
            let s = (1.0 - z * z).sqrt();
            let d = DVec3::new(s * cos, s * sin, z);
            let one = walk_single(&eye, disc, [0.0; 2], d, 1.0);
            let two = walk_double(&eye, disc, [0.0; 2], d, 0.3);
            let off = match (one, two) {
                (Came::Hole, Came::Hole) => continue,
                (Came::Sky(p, x), Came::Sky(q, y)) => p.distance(q).max((x / y - 1.0).abs()),
                (Came::Disc { r, shift, .. }, Came::Disc { r: q, shift: y, .. }) => {
                    (r / q - 1.0).abs().max((shift / y - 1.0).abs())
                }
                _ => {
                    other += 1;
                    continue;
                }
            };
            lit += 1;
            far += usize::from(off > 0.02);
        }
        let r = eye.at().0;
        println!(
            "spin {a}, at {r:.3}: {lit} rays see light, {far} elsewhere, {other} something else"
        );
        assert!(
            lit > n * n / 2 && other * 200 < lit && far * 50 < lit,
            "spin {a}"
        );
    }
}

/// The disc's texture is painted ahead, a strip for each picture: nothing of it is left
/// out or done twice, what is shown is never old, and no picture paints much more than
/// the others.
#[test]
fn the_disc_is_painted_ahead_and_never_old() {
    // How long clumps live at the inner edge, and how far apart pictures are: without
    // spin and with the most, at 60 and at 144 pictures a second.
    for (lives, step) in [(38.8, 0.2), (38.8, 0.083), (6.3, 0.2), (6.3, 0.083)] {
        let mut painter = Painter::new();
        let (mut then, mut there) = (400.0, 0.0);
        let (mut oldest, mut most, mut swaps) = (0.0f64, 0.0f64, 0);
        for k in 0..600 {
            // Pictures do not come quite evenly.
            then += step * [1.0, 1.2, 0.9, 1.0, 0.7, 1.4][k % 6];
            let paint = painter.go(then, lives, k > 0);
            if paint.swap {
                assert_eq!(there, 1.0, "shown before it is done");
                (there, swaps) = (0.0, swaps + 1);
            }
            match paint.what {
                Some(Strip::Whole) => assert_eq!(k, 0, "painted at once"),
                Some(Strip::Next(_, from, to)) => {
                    assert_eq!(from, there);
                    most = most.max(to - from);
                    there = to;
                }
                None => {}
            }
            if k > 30 {
                oldest = oldest.max((then - painter.shown).abs());
            }
        }
        println!(
            "{lives} {step}: at most {:.3} of a life old",
            oldest / lives
        );
        assert!(oldest < (0.03 * lives).max(2.5 * step) && most < 0.34 && swaps > 40);
    }
}

/// A jump in time, another disc, or gas that races: painted at once, as it must be. While
/// time stands still nothing is painted without end.
#[test]
fn the_disc_is_painted_at_once_after_a_jump() {
    let mut painter = Painter::new();
    let whole = Some(Strip::Whole);
    assert_eq!(painter.go(0.0, 38.8, false).what, whole);
    assert_ne!(painter.go(0.2, 38.8, true).what, whole);
    assert_eq!(painter.go(50.0, 38.8, true).what, whole);
    assert_eq!(painter.shown, 50.0);
    assert_eq!(painter.go(50.2, 38.8, false).what, whole);
    // Back in time.
    assert_eq!(painter.go(20.0, 38.8, true).what, whole);
    for k in 1..20 {
        let then = 20.0 + 3.2 * f64::from(k);
        assert_eq!(painter.go(then, 6.3, true).what, whole);
        assert_eq!(painter.shown, then);
    }
    painter.go(81.0, 6.3, true);
    let strips = (0..50).filter(|_| painter.go(81.0, 6.3, true).what.is_some());
    assert!(strips.count() <= 12);
}

/// A giant of 100 billion Suns that shines with 1% of the most it could. The numbers are
/// from sums that share nothing with ours: the integral of Page and Thorne over the orbits
/// themselves. The faster it spins, the farther in the disc goes and the hotter it is
/// there. Farther out it gets cooler, because less gas is enough for the same light.
#[test]
fn spin_heats_the_middle_of_a_disc_and_cools_the_rest() {
    let matter = Matter {
        suns: 1e11,
        fed: light::Fed::Eddington(0.01),
    };
    for (a, inner, hottest, at_20) in [
        (0.0, 6.0, 7_022.0, 5_384.0),
        (0.5, 4.233, 8_524.0, 5_247.0),
        (0.9, 2.321, 12_198.0, 4_776.0),
        (0.998, 1.237, 19_727.0, 4_110.0),
    ] {
        let spin = Spin { a };
        let near = |x: f64, y: f64| (x / y - 1.0).abs() < 1e-3;
        assert!(near(spin.last_circle(), inner), "spin {a}");
        let (at, _) = light::hottest(spin);
        let (hot, far) = (matter.kelvin(spin, at), matter.kelvin(spin, 20.0));
        assert!(
            near(hot, hottest) && near(far, at_20),
            "spin {a}: {hot}, {far}"
        );
    }
}

/// Of a cool disc only a small patch glows. That was less than the 2% that the light meter
/// leaves out, and so it was burnt out, up to millions of times. The known holes are shown
/// as before.
#[test]
fn a_small_patch_that_glows_is_not_burnt_out() {
    let look = |disc: &Disc| {
        let far = disc.outer > light::EDGE;
        let (far, above, wide) = if far {
            (80.0, 9.0, 40f64)
        } else {
            (36.0, 7.0, 38.0)
        };
        let mut seen = Seen::at(far, above, HOME);
        seen.tan = (0.5 * wide.to_radians()).tan();
        seen.accurate = true;
        // Bare, white is the brightest place.
        let most = disc.metered(&seen, 16.0 / 9.0).0;
        seen.camera = true;
        let (white, infrared) = disc.metered(&seen, 16.0 / 9.0);
        (most / white, infrared)
    };
    for hole in &light::KNOWN {
        let mut disc = Disc {
            spin: Spin { a: hole.spin },
            outer: hole.ends,
            ..Disc::default()
        };
        disc.matter = Matter {
            suns: hole.suns,
            fed: hole.fed,
        };
        let burns = look(&disc).0;
        assert!((1.0..6.0).contains(&burns), "{}: {burns}", hole.name);
    }
    for a in [0.0, 0.9, 0.998] {
        for share in [1.0, 0.1, 0.01, 1e-3, 1e-4, 1e-5, 1e-6] {
            let disc = Disc {
                spin: Spin { a },
                matter: Matter {
                    suns: 1e11,
                    fed: light::Fed::Eddington(share),
                },
                outer: 90.0,
                ..Disc::default()
            };
            let (burns, infrared) = look(&disc);
            assert!(burns < BURNS * 1.001, "spin {a}, share {share}: {burns}");
            // Where so much of it is dark, the window says why.
            if share <= 1e-3 || (share, a) == (0.01, 0.998) {
                assert!(infrared > 0.2, "spin {a}, share {share}: {infrared}");
            }
            if share >= 0.1 {
                assert!(infrared < 0.05, "spin {a}, share {share}: {infrared}");
            }
        }
    }
}
