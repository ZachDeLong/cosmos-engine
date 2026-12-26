//! What a star looks like, measured on the card: against the table of
//! docs/FLIGHT.md, section 1.

use super::above::{Above, LOOP_POINTS};
use super::*;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: Depth = Depth {
    format: wgpu::TextureFormat::Depth32Float,
    compare: wgpu::CompareFunction::GreaterEqual,
};

fn half(b: [u8; 2]) -> f64 {
    let x = u16::from_le_bytes(b) as i32;
    let (power, part) = ((x >> 10) & 31, (x & 1023) as f64 / 1024.0);
    if power == 31 {
        return f64::NAN;
    }
    let size = part + (power > 0) as i32 as f64;
    (1 - (x >> 15) * 2) as f64 * size * 2f64.powi(power.max(1) - 15)
}

/// A star of one's own to look at, without a window.
struct Stage<'a> {
    /// Depth is 1 close to the eye, or 0.
    reversed: bool,
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    pipes: Pipes,
    size: (u32, u32),
    hdr: wgpu::Texture,
    depth: wgpu::TextureView,
}

/// Where from: a place above the star by longitude, latitude and height in
/// radii, tipped up by degrees.
#[derive(Clone, Copy)]
struct From(f64, f64, f64, f64);

impl<'a> Stage<'a> {
    fn new(ctx: &'a cosmos_gpu::GpuContext, size: (u32, u32)) -> Self {
        Self::with(ctx, size, true)
    }

    fn with(ctx: &'a cosmos_gpu::GpuContext, size: (u32, u32), reversed: bool) -> Self {
        let rule = Depth {
            compare: match reversed {
                true => DEPTH.compare,
                false => wgpu::CompareFunction::LessEqual,
            },
            ..DEPTH
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let make = |format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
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
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        let depth = make(DEPTH.format, wgpu::TextureUsages::empty());
        Self {
            reversed,
            device,
            queue,
            pipes: Pipes::new(device, queue, HDR, rule),
            size,
            hdr: make(HDR, wgpu::TextureUsages::COPY_SRC),
            depth: depth.create_view(&Default::default()),
        }
    }

    fn sun(&self, star: Star, grade: Grade) -> Sun {
        let mut sun = Sun::new(self.device, self.queue, &self.pipes, star, grade);
        sun.wait(self.device, self.queue, &self.pipes);
        sun
    }

    fn draw(
        &self,
        sun: &mut Sun,
        from: From,
        minutes: f64,
        eye: f64,
        behind: [f64; 3],
        at: f32,
    ) -> Vec<DVec3> {
        self.draw_all(&mut [(sun, DVec3::ZERO)], from, minutes, eye, behind, at)
    }

    /// Red, green and blue of every pixel. The background is `behind`, at a
    /// depth of `at`. Each star is moved by so many Mm; the eye is above the
    /// first.
    fn draw_all(
        &self,
        suns: &mut [(&mut Sun, DVec3)],
        from: From,
        minutes: f64,
        eye: f64,
        behind: [f64; 3],
        at: f32,
    ) -> Vec<DVec3> {
        let From(lon, lat, high, tip) = from;
        let back = place(lon, lat);
        let (sn, cs) = tip.to_radians().sin_cos();
        let right = DVec3::Z.cross(back).normalize();
        let north = back.cross(right);
        let up = north * cs + back * sn;
        let tan = 0.344_327_6;
        let tan = [tan * self.size.0 as f64 / self.size.1 as f64, tan];
        let view = View {
            right,
            up,
            tan,
            size: self.size,
            // The other way round it is 1 at infinity.
            clip: match self.reversed {
                true => endless(right, up, tan, 0.1),
                false => {
                    let flip = Mat4::from_translation(Vec3::Z)
                        * Mat4::from_scale(Vec3::new(1.0, 1.0, -1.0));
                    flip * endless(right, up, tan, 0.1)
                }
            },
            unit: 1.0,
        };
        let eye_at = back * suns[0].0.star.radius * (1.0 + high);
        let seen = |moved: DVec3| Seen {
            view: &view,
            middle: moved - eye_at,
            turn: DQuat::IDENTITY,
            minutes,
            eye,
            light: Some(1.0),
            outshine: 0.0,
        };
        let mut enc = self.device.create_command_encoder(&Default::default());
        for (sun, moved) in suns.iter_mut() {
            let seen = seen(*moved);
            sun.prepare(self.device, self.queue, &mut enc, &self.pipes, &seen);
        }
        let view = self.hdr.create_view(&Default::default());
        let [r, g, b] = behind;
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(at),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for (sun, _) in suns.iter() {
                sun.draw(&self.pipes, &mut pass);
            }
        }
        let c = crate::bench::encode_capture(self.device, &mut enc, &self.hdr);
        self.queue.submit([enc.finish()]);
        c.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = c.buffer.slice(..).get_mapped_range().expect("mapped");
        data.chunks(c.row as usize)
            .flat_map(|row| row.as_chunks::<8>().0[..self.size.0 as usize].to_vec())
            .map(|p| DVec3::from_array([0, 2, 4].map(|i| half([p[i], p[i + 1]]))))
            .collect()
    }

    fn at(&self, picture: &[DVec3], x: u32, y: u32) -> f64 {
        picture[(y * self.size.0 + x) as usize].dot(Y)
    }
}

const BLACK: [f64; 3] = [0.0; 3];

/// Coarse, so that a test is quick on any card.
const SMALL: Grade = Grade {
    map: 256,
    grains: 1024,
    ..Grade::PLAIN
};

fn plain(mut star: Star) -> Star {
    star.spots.clear();
    star
}

fn middle_of(mut all: Vec<f64>) -> f64 {
    all.sort_by(f64::total_cmp);
    all[all.len() / 2]
}

/// The star gets darker towards its edge as the Sun was measured to (Allen at
/// 550 nm), to within a twentieth of the light of the middle.
#[test]
fn the_edge_is_as_dark_as_measured() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (512, 512));
    let mut star = plain(Star::sun());
    star.contrast = 0.0;
    let mut sun = stage.sun(star, SMALL);
    let picture = stage.draw(&mut sun, From(20.0, 10.0, 2.35, 0.0), 3.0, 1.0, BLACK, 0.0);
    let full = stage.at(&picture, 256, 256);
    assert!((full - 1.0).abs() < 0.03, "{full}");
    let (away, r) = (3.35f64, sun.disc);
    let mut most: f64 = 0.0;
    for x in 256..(256.0 + 0.985 * r) as u32 {
        // How the line of sight meets the surface there.
        let off = (x as f64 + 0.5 - 256.0) / r / (1.0 - 1.0 / (away * away)).sqrt() / away;
        let slant = off.atan().sin() * away;
        let mu = (1.0 - slant * slant).max(0.0).sqrt();
        let allen = 0.3 + 0.93 * mu - 0.23 * mu * mu;
        let light = stage.at(&picture, x, 256) / full;
        most = most.max((light - allen).abs());
    }
    eprintln!("edge: at most {most:.3} from Allen");
    assert!(most < 0.05, "{most}");
}

/// Grains are about 1,200 km wide, their light varies by 14%, and half of the
/// picture is another one after five minutes.
#[test]
fn grains_are_as_large_and_as_lively_as_measured() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (512, 512));
    let mut sun = stage.sun(plain(Star::sun()), SMALL);
    let high = 0.10;
    let mut look = |minutes| {
        let from = From(33.0, 21.0, high, 0.0);
        let p = stage.draw(&mut sun, from, minutes, 1.0, BLACK, 0.0);
        p.iter().map(|c| c.dot(Y)).collect::<Vec<f64>>()
    };
    let start = look(40.0);
    let n = start.len() as f64;
    let mean = |a: &[f64]| a.iter().sum::<f64>() / n;
    let (m, cov) = (mean(&start), |a: &[f64], b: &[f64]| {
        let (x, y) = (mean(a), mean(b));
        a.iter().zip(b).map(|(p, q)| (p - x) * (q - y)).sum::<f64>() / n
    });
    let varies = cov(&start, &start).sqrt() / m;
    assert!((0.11..0.18).contains(&varies), "light varies by {varies}");

    // Bright patches: those that hold half of all bright ground are this wide.
    let mm = 2.0 * 0.344_327_6 * high * SUN_RADIUS / 512.0;
    let mut seen: Vec<bool> = start.iter().map(|x| *x < 1.02 * m).collect();
    let mut wide = Vec::new();
    for i in 0..seen.len() {
        let (mut todo, mut area) = (vec![i], 0);
        while let Some(j) = todo.pop() {
            if std::mem::replace(&mut seen[j], true) {
                continue;
            }
            area += 1;
            let (x, y) = (j % 512, j / 512);
            let next = [(x > 0, j.wrapping_sub(1)), (x < 511, j + 1)];
            let more = [(y > 0, j.wrapping_sub(512)), (y < 511, j + 512)];
            todo.extend(next.iter().chain(&more).filter(|n| n.0).map(|n| n.1));
        }
        let across = (4.0 * area as f64 / std::f64::consts::PI).sqrt() * mm;
        if across > 0.35 {
            wide.push(across);
        }
    }
    let usual = middle_of(wide);
    assert!((0.8..1.7).contains(&usual), "{usual} Mm wide");

    let like = |b: &[f64]| cov(&start, b) / (cov(&start, &start) * cov(b, b)).sqrt();
    let (soon, later) = (like(&look(45.0)), like(&look(60.0)));
    eprintln!(
        "grains: light varies by {varies:.3}, middle one {usual:.2} Mm wide, \
         likeness {soon:.2} after 5 minutes, {later:.2} after 20"
    );
    assert!((0.3..0.7).contains(&soon), "{soon} after 5 minutes");
    assert!(later < 0.25, "{later} after 20 minutes");
}

/// The dark middle of a spot shines as 4,100 K on the Sun and 3,150 K on half a
/// Sun: with 13% and 22% of the light around it.
#[test]
fn spots_are_as_dark_as_their_temperature() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (256, 256));
    for (star, want) in [(Star::sun(), 0.13), (Star::half(), 0.22)] {
        let mut star = plain(star);
        star.group(10.0, 5.0, 12.0, 80.0);
        let mut sun = stage.sun(star, SMALL);
        let picture = stage.draw(&mut sun, From(10.0, 5.0, 0.3, 0.0), 0.0, 1.0, BLACK, 0.0);
        let at = |x: std::ops::Range<u32>, y: std::ops::Range<u32>| {
            let all = y.flat_map(|y| x.clone().map(move |x| (x, y)));
            middle_of(all.map(|(x, y)| stage.at(&picture, x, y)).collect())
        };
        let share = at(125..131, 125..131) / at(0..256, 0..40);
        eprintln!("spot: {share:.3} of the light around it, {want} wanted");
        assert!((share - want).abs() < 0.04, "{share} instead of {want}");
    }
}

/// The same star at the same time is the same picture, whatever was drawn
/// before, and with either grade there is a number in every pixel. The last bit
/// of a few dark pixels may differ on the graphics built into a Ryzen.
#[test]
fn the_same_time_gives_the_same_picture() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (240, 136));
    let shares = [1.0, 0.5];
    for (star, share) in [Star::sun(), Star::half(), Star::wolf_rayet()]
        .iter()
        .flat_map(|s| shares.map(|k| (s, k)))
    {
        let grade = Grade { share, ..SMALL };
        let (mut a, mut b) = (
            stage.sun(star.clone(), grade),
            stage.sun(star.clone(), grade),
        );
        for (high, tip) in [
            (9000.0, 0.0),
            (40.0, 0.0),
            (2.35, 0.0),
            (0.085, 64.0),
            (0.05, 100.0),
        ] {
            let from = From(7.5, -4.5, high, tip);
            // One goes there step by step, the other at once.
            for k in 0..12 {
                stage.draw(&mut a, from, 7.0 + 0.7 * k as f64, 0.0, BLACK, 0.0);
            }
            for eye in [0.0, 0.4, 1.0] {
                let p = stage.draw(&mut a, from, 17.3, eye, BLACK, 0.0);
                let q = stage.draw(&mut b, from, 17.3, eye, BLACK, 0.0);
                assert!(p.iter().all(|c| c.is_finite()), "{high}, {eye}");
                let apart = p.iter().zip(&q).filter(|(a, b)| a != b).count();
                let most = p.iter().zip(&q).map(|(a, b)| (*a - *b).abs().max_element());
                let most = most.fold(0.0, f64::max);
                assert!(
                    apart < 10 && most < 1e-5,
                    "{high}, {eye}: {apart} pixels, by {most}"
                );
                assert!(p.iter().any(|c| c.x > 0.0), "{high}, {eye}: nothing there");
            }
        }
    }
}

/// Without waiting, what a frame lacks comes up over the next ones, and a
/// frame never paints more than it may.
#[test]
fn nothing_is_painted_in_a_rush() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (64, 36));
    let grade = Grade {
        tiles: 1,
        map: 512,
        grains: 256,
        ..Grade::PLAIN
    };
    let mut sun = Sun::new(
        ctx_device(&stage),
        stage.queue,
        &stage.pipes,
        Star::sun(),
        grade,
    );
    let from = From(7.5, -4.5, 2.35, 0.0);
    let mut last = 0.0;
    for k in 0..400 {
        stage.draw(&mut sun, from, 5.0 + k as f64 / 60.0, 0.0, BLACK, 0.0);
        assert!(sun.painted.iter().all(|n| *n <= 1), "{:?}", sun.painted);
        let now = sun.painted_in[0];
        assert!(now >= last && now <= last + 0.04);
        last = now;
    }
    assert_eq!(last, 1.0);
    // Nor at all while the star is a dot, or grains that nobody could see.
    assert_eq!((sun.painted[1], sun.painted_in[1]), (0, 0.0));
    let far = From(7.5, -4.5, 3000.0, 0.0);
    stage.draw(&mut sun, far, 40.0, 0.0, BLACK, 0.0);
    assert_eq!(sun.painted, [0; 2]);
    // Close by they come up as well.
    let near = From(7.5, -4.5, 0.05, 0.0);
    for k in 0..200 {
        stage.draw(&mut sun, near, 40.0 + k as f64 / 60.0, 0.0, BLACK, 0.0);
    }
    assert_eq!(sun.painted_in, [1.0; 2]);
}

/// However few frames there are, the filter's picture is finished and seen, in
/// as many frames as it has tiles to paint. Then time goes on there without a
/// jump, only slower if the card cannot keep up.
#[test]
fn a_slow_card_has_a_picture_too() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (64, 36));
    let from = From(7.5, -4.5, 2.35, 0.0);
    // Of 24 tiles in all, for four minutes.
    let grade = Grade { tiles: 2, ..SMALL };
    for each in [1.0 / 60.0, 0.3, 0.4, 1.0, 5.0, 60.0] {
        let star = Star::sun();
        let mut sun = Sun::new(ctx_device(&stage), stage.queue, &stage.pipes, star, grade);
        let mut minutes = 5.0;
        // Where in time what is seen is.
        let mut last: Option<f64> = None;
        for k in 1..=200 {
            stage.draw(&mut sun, from, minutes, 0.0, BLACK, 0.0);
            minutes += each;
            assert!(
                k < 12 || sun.painted_in[0] > 0.0,
                "{each}: nothing after {k}"
            );
            if sun.painted_in[0] == 0.0 {
                continue;
            }
            let shown = sun.map.pair[sun.map.front].moment.expect("painted");
            let now = (shown as f64 + sun.parts[0] as f64) * grade.map_every;
            let step = last.map_or(0.0, |l| now - l);
            assert!(step > -1e-3, "{each}: back by {step} at {k}");
            assert!(step < each.min(4.0) + 1e-3, "{each}: on by {step} at {k}");
            last = Some(now);
        }
        assert_eq!(sun.painted_in[0], 1.0);
    }
}

/// A quick card that has to wake up first is a quick one, and a slow one is
/// measured once.
#[test]
fn a_card_may_wake_up_before_it_counts() {
    for (times, want, tries) in [
        (vec![16.0, 7.0], 7.0, 2),
        (vec![5.7], 5.7, 1),
        (vec![52.6], 52.6, 1),
        (vec![20.0, 14.0, 15.0], 14.0, 3),
    ] {
        let mut next = times.iter();
        let got = best(|| *next.next().expect("not asked again"));
        assert_eq!((got, times.len() - next.len()), (want, tries), "{times:?}");
    }
}

fn ctx_device<'a>(stage: &Stage<'a>) -> &'a wgpu::Device {
    stage.device
}

/// A star hides what is behind it, and what is before it hides the star, with
/// depth kept either way round.
#[test]
fn a_star_has_a_place_among_other_things() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let green = [0.0, 7.0, 0.0];
    for (star, reversed) in [
        (Star::sun(), true),
        (Star::sun(), false),
        (Star::wolf_rayet(), true),
        (Star::wolf_rayet(), false),
    ] {
        let stage = Stage::with(ctx, (128, 128), reversed);
        let near = 0.1 / star.radius as f32;
        let mut sun = stage.sun(star, SMALL);
        let from = From(0.0, 0.0, 2.35, 0.0);
        // Depth is `near` over the distance: two radii away, or eight.
        let depth = |d: f32| if reversed { d } else { 1.0 - d };
        let before = stage.draw(&mut sun, from, 1.0, 0.0, green, depth(near / 2.0));
        let behind = stage.draw(&mut sun, from, 1.0, 0.0, green, depth(near / 8.0));
        let middle = 64 * 128 + 64;
        assert!(
            (before[middle].y - 7.0).abs() < 0.01,
            "{:?}",
            before[middle]
        );
        assert!(behind[middle].y < 3.0, "{:?}", behind[middle]);
    }
}

/// Two stars in one picture: each is what it is alone, but for the other's
/// glow, and the nearer one hides the other whichever is drawn first.
#[test]
fn two_stars_share_a_scene() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (256, 144));
    let (mut sun, mut half) = (
        stage.sun(plain(Star::sun()), SMALL),
        stage.sun(plain(Star::half()), SMALL),
    );
    let from = From(0.0, 0.0, 6.0, 0.0);
    // Seen from the x axis, y is to the right.
    let beside = DVec3::new(0.0, 2.6 * SUN_RADIUS, 0.0);
    let alone = stage.draw(&mut sun, from, 3.0, 1.0, BLACK, 0.0);
    let mut both = [(&mut sun, DVec3::ZERO), (&mut half, beside)];
    let two = stage.draw_all(&mut both, from, 3.0, 1.0, BLACK, 0.0);
    let middle = 72 * 256 + 128;
    assert!((two[middle] - alone[middle]).abs().max_element() < 0.05);
    let pixel = 2.0 * 0.344_327_6 / 144.0 * 7.0 * SUN_RADIUS;
    let there = middle + (beside.y / pixel) as usize;
    assert!(
        two[there].dot(Y) > 0.9 && alone[there].dot(Y) < 0.1,
        "{:?}",
        two[there]
    );

    let before = DVec3::new(2.0 * SUN_RADIUS, 0.0, 0.0);
    let mut one = [(&mut half, before), (&mut sun, DVec3::ZERO)];
    // The eye goes by the first of the two.
    let near = From(0.0, 0.0, 13.0, 0.0);
    let first = stage.draw_all(&mut one, near, 3.0, 1.0, BLACK, 0.0);
    one.reverse();
    let near = From(0.0, 0.0, 14.0 * 0.501 - 1.0, 0.0);
    let last = stage.draw_all(&mut one, near, 3.0, 1.0, BLACK, 0.0);
    // Half a Sun is redder.
    let red = |c: DVec3| c.x / c.y;
    assert!(red(first[middle]) > 1.2 && red(last[middle]) > 1.2);
    assert!((first[middle] - last[middle]).abs().max_element() < 0.05);
}

/// Nothing flickers when the camera moves by parts of a pixel: the light of a
/// small square of the picture changes evenly.
#[test]
fn a_slow_camera_sees_no_shimmer() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (384, 216));
    let grade = Grade { map: 1024, ..SMALL };
    for (high, tip) in [(2.35, 0.0), (0.6, 0.0), (0.12, 0.0), (0.085, 50.0)] {
        let mut sun = stage.sun(Star::sun(), grade);
        // A quarter of a pixel of the middle at a time.
        let step = (0.25 * 2.0 * 0.344_327_6 * high / 216.0f64).to_degrees();
        let frames: Vec<Vec<f64>> = (0..5)
            .map(|k| {
                let from = From(-40.0 + step * k as f64, 8.0, high, tip);
                let p = stage.draw(&mut sun, from, 9.0, 0.0, BLACK, 0.0);
                let square = |i: usize| {
                    let (x, y) = (i % 48 * 8, i / 48 * 8);
                    let all = (0..64).map(|k| p[(y + k / 8) * 384 + x + k % 8].dot(Y));
                    all.sum::<f64>() / 64.0
                };
                (0..48 * 27).map(square).collect()
            })
            .collect();
        let (mut worst, mut at) = (0.0f64, 0);
        let mut sum = 0.0;
        for i in 0..48 * 27 {
            for three in frames.windows(3) {
                let [a, b, c] = [0, 1, 2].map(|k| three[k][i]);
                let bump = (a - 2.0 * b + c).abs() / b.max(0.2);
                if bump > worst {
                    (worst, at) = (bump, i);
                }
                sum += bump;
            }
        }
        let usual = sum / (48.0 * 27.0 * 3.0);
        eprintln!(
            "high {high}: usual {usual:.5}, worst {worst:.4} at {} {}, of light {:.2}",
            at % 48,
            at / 48,
            frames[1][at]
        );
        assert!(usual < 0.0025 && worst < 0.06, "{high}: {usual}, {worst}");
    }
}

/// The surface changes evenly: no frame differs from the one before it much
/// more than others do, also where one painted moment gives way to the next.
#[test]
fn nothing_pops() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let stage = Stage::new(ctx, (192, 108));
    for (star, high, tip) in [
        (Star::sun(), 2.35, 0.0),
        (Star::sun(), 0.085, 64.0),
        (Star::half(), 0.5, 0.0),
        (Star::wolf_rayet(), 3.0, 0.0),
    ] {
        // A flare is meant to be sudden.
        let star = Star {
            flares: false,
            ..star
        };
        let mut sun = stage.sun(star, SMALL);
        let from = From(7.5, -4.5, high, tip);
        let mut last: Option<Vec<DVec3>> = None;
        let mut steps = Vec::new();
        for k in 0..260 {
            let p = stage.draw(&mut sun, from, 6.9 + k as f64 / 60.0, 0.0, BLACK, 0.0);
            if let Some(q) = &last {
                let sum: f64 = p.iter().zip(q).map(|(a, b)| (a - b).abs().dot(Y)).sum();
                steps.push(sum / p.len() as f64);
            }
            last = Some(p);
        }
        let most = steps.iter().copied().fold(0.0, f64::max);
        let when = steps.iter().position(|s| *s == most);
        let usual = middle_of(steps);
        eprintln!("high {high}: usual {usual:.6}, most {most:.6} at {when:?}");
        assert!(usual > 1e-5, "{high}: nothing moves");
        assert!(most < 2.5 * usual, "{high}: {most} after {usual}");
    }
}

/// The grades that show one flare at a time show the strongest, come from one to the next
/// without a jump, and not always over the same spots.
#[test]
fn flares_come_and_go() {
    let star = Star::sun_in(Activity::Very);
    let mut known = rhythm::Known::default();
    let mut last = flare(known.around(&star, 0.0), 0.0);
    let (mut most, mut groups) = (0.0f64, vec![]);
    for k in 0..4 * 1440 * 12 {
        let minutes = k as f64 / 12.0;
        let now = flare(known.around(&star, minutes), minutes);
        let strong = |f: Option<Flare>| f.map_or(0.0, |f| f.strong);
        assert!((0.0..=1.0).contains(&strong(now)));
        assert!((strong(now) - strong(last)).abs() < 0.08, "a jump at {k}");
        if let (Some(a), Some(b)) = (now, last)
            && a.group != b.group
        {
            assert!(
                a.strong < 0.06 && b.strong < 0.06,
                "it leaps from {b:?} to {a:?}"
            );
        }
        most = most.max(strong(now));
        groups.extend(now.map(|f| f.group));
        last = now;
    }
    groups.sort_unstable();
    groups.dedup();
    assert!(most > 0.4 && groups.len() > 7, "{most}, {groups:?}");
    assert!(rhythm::list(&Star::wolf_rayet(), 0.0, 5000.0).is_empty());
}

/// Loops start and end at the ground, clouds follow the ground, and both are
/// the same every time.
#[test]
fn loops_come_down_again() {
    for star in [Star::sun(), Star::half()] {
        let (a, b) = (Above::of(&star), Above::of(&star));
        assert!(a.points == b.points && a.threads == b.threads && a.paths == b.paths);
        assert!(a.threads.len() > 2000 && a.cloud_count() > 5);
        let high = |p: &[f32; 4]| Vec3::from_slice(p).length() as f64 - star.radius;
        for one in a.points.chunks(LOOP_POINTS) {
            let ends = [high(&one[0]), high(&one[LOOP_POINTS - 1])];
            assert!(ends.iter().all(|h| h.abs() < 5.0), "{ends:?}");
            let top = one.iter().map(high).fold(0.0, f64::max);
            assert!(top > 0.1 * star.scale && top < 0.4 * star.radius, "{top}");
            assert!(one.iter().flatten().all(|x| x.is_finite()));
        }
        assert!(a.paths.iter().step_by(2).all(|p| high(p).abs() < 1.0));
    }
}

/// The closer to the middle of the disc, the brighter and the paler; the tables
/// are those of `flight-sun.rs`.
#[test]
fn colours_follow_the_temperature() {
    let full = black_body(5772.0 * MIDDLE).dot(Y);
    let ratio = black_body(4100.0).dot(Y) / full;
    assert!((ratio - 0.13).abs() < 0.01, "{ratio}");
    let true_sun = shown(5772.0 * MIDDLE, 5772.0, true);
    assert!((true_sun.dot(Y) - 1.0).abs() < 1e-9);
    let (rim, middle) = (
        shown(5772.0 * 0.84, 5772.0, false),
        shown(5772.0 * MIDDLE, 5772.0, false),
    );
    assert!(rim.dot(Y) < middle.dot(Y));
    assert!(rim.x / rim.y > middle.x / middle.y);
    // The table keeps small and large numbers to a thousandth.
    for x in [6e-5, 0.013, 0.5, 1.0, 1.999, 21.7] {
        let back = half(half_float(x).to_le_bytes());
        assert!((back / x - 1.0).abs() < 1e-3, "{x} {back}");
    }
    assert_eq!(half_float(0.0), 0);
}
