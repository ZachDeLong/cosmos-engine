//! What the drawing of the ring that the game starts with, and of its planet, may not do
//! (research/notes/opening-ring-light.md).

use super::*;
use crate::camera::Camera;

pub(super) const SIZE: (u32, u32) = (960, 540);

/// A picture of the planet, and of a ring of `n` particles that lie evenly but where `gone` says
/// that there are none. Without a ring, of space alone. In numbers from 0 to 255.
pub(super) struct Easel {
    ctx: &'static cosmos_gpu::GpuContext,
    pub(super) renderer: Renderer,
    pub(super) frame: FrameUniform,
    /// Ice that a moon has knocked up. Only in a ring of at most a million particles.
    flown: Vec<Vec3>,
    /// Where there is no ice, and how far around.
    hole: (Vec3, f32),
}

impl Easel {
    pub(super) fn new(ctx: &'static cosmos_gpu::GpuContext, eye: Vec3) -> Self {
        let mut renderer =
            Renderer::new(&ctx.device, &ctx.queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        renderer.theme = Theme::Saturn;
        renderer.set_discs(&ctx.queue, &[([0.0; 3], crate::PLANET_DISC, [0.5; 3])]);
        let mut cam = Camera::new();
        (cam.now.target, cam.now.distance) = (Vec3::ZERO, eye.length());
        cam.now.yaw = eye.y.atan2(eye.x);
        cam.now.pitch = (eye.z / eye.length()).asin();
        assert!(cam.eye().distance(eye) < 1e-3, "{} {eye}", cam.eye());
        let mut frame = super::tests::seen_from(&cam, SIZE);
        // As the game starts.
        (frame.intensity, frame.exposure) = (0.018, 1.3);
        Self {
            ctx,
            renderer,
            frame,
            flown: Vec::new(),
            hole: (Vec3::ZERO, 0.0),
        }
    }

    fn picture(&mut self, n: Option<u32>, gone: impl Fn(f64) -> bool) -> Vec<f32> {
        let all = self.colours(n, gone);
        all.iter().map(|p| (p[0] + p[1] + p[2]) / 3.0).collect()
    }

    pub(super) fn colours(&mut self, n: Option<u32>, gone: impl Fn(f64) -> bool) -> Vec<[f32; 3]> {
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let (wide, plane) = (SIZE.0 as usize, (SIZE.0 * SIZE.1) as usize);
        let mut counters = vec![0u32; 2 * plane];
        let mut state = 1u64;
        let mut chance = || {
            // SplitMix64.
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as f64 / 2f64.powi(64)
        };
        let (from, to) = (RING_R_MIN.powi(2), RING_R_MAX.powi(2));
        let eye = self.frame.eye();
        let view_proj = self.frame.view_proj;
        let mut count = |p: Vec3, plane: usize, much: u32| {
            // The planet hides what is behind it.
            let way = (p - eye).normalize();
            let along = -eye.dot(way);
            if (eye + way * along).length() < crate::PLANET_DISC && along < p.distance(eye) {
                return;
            }
            let at = view_proj * p.extend(1.0);
            let x = (at.x / at.w * 0.5 + 0.5) * SIZE.0 as f32 - 0.5;
            let y = (0.5 - at.y / at.w * 0.5) * SIZE.1 as f32 - 0.5;
            let (i, j) = (x.floor(), y.floor());
            if i < 0.0 || j < 0.0 || i as u32 + 1 >= SIZE.0 || j as u32 + 1 >= SIZE.1 {
                return;
            }
            // 16 for each particle, on four pixels (`compact::add_light`).
            let a = ((x - i) * 4.0).round() as u32;
            let b = ((y - j) * 4.0).round() as u32;
            let at = plane + j as usize * wide + i as usize;
            let mut add = |at: usize, part: u32| {
                let sum = counters[at].checked_add(part * much);
                counters[at] = sum.expect("too many on a pixel");
            };
            add(at, (4 - a) * (4 - b));
            add(at + 1, a * (4 - b));
            add(at + wide, (4 - a) * b);
            add(at + wide + 1, a * b);
        };
        for _ in 0..n.unwrap_or(0) {
            let r = (from + (to - from) * chance()).sqrt();
            let (s, c) = (chance() * std::f64::consts::TAU).sin_cos();
            let p = Vec3::new((r * c) as f32, (r * s) as f32, 0.0);
            if !gone(r) && p.distance(self.hole.0) >= self.hole.1 {
                count(p, 0, 1);
            }
        }
        // What has splashed counts ten times, in the upper half of the second counter.
        for p in &self.flown {
            count(*p, plane, 10 << 16);
        }
        let bytes: Vec<u8> = counters.iter().flat_map(|c| c.to_le_bytes()).collect();
        let image = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&image, 0, &bytes);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let onto = target.create_view(&Default::default());
        let ring = RingSource::Light(image.as_entire_buffer_binding(), n.unwrap_or(3_000_000));
        let mut enc = device.create_command_encoder(&Default::default());
        self.renderer.encode(
            device,
            queue,
            &mut enc,
            &onto,
            SIZE,
            &self.frame,
            ring,
            false,
        );
        let c = crate::bench::encode_capture(device, &mut enc, &target);
        queue.submit([enc.finish()]);
        let all = c.buffer.slice(..);
        all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        let done = device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        let data = all.get_mapped_range().expect("mapped");
        let row = |y: u32| {
            let row = &data[(y * c.row) as usize..];
            let row = &row.as_chunks::<4>().0[..wide];
            row.iter()
                .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
                .collect::<Vec<_>>()
        };
        (0..SIZE.1).flat_map(row).collect()
    }

    /// The line of sight through a pixel.
    fn way(&self, k: usize) -> Vec3 {
        let (x, y) = (k as u32 % SIZE.0, k as u32 / SIZE.0);
        let x = (x as f32 + 0.5) / SIZE.0 as f32 * 2.0 - 1.0;
        let y = 1.0 - (y as f32 + 0.5) / SIZE.1 as f32 * 2.0;
        let at = |z: f32| {
            let p = self.frame.view_proj.inverse() * glam::Vec4::new(x, y, z, 1.0);
            p.truncate() / p.w
        };
        let way = (at(0.5) - self.frame.eye()).normalize();
        let ahead = -self.frame.eye();
        way * way.dot(ahead).signum()
    }
}

/// The light that a number of a picture stands for: the curve of `tone_fs` backwards.
fn light(x: f32) -> f64 {
    let shown = (x as f64 / 255.0).powf(2.2).min(0.999);
    2.0 * ((1.0 - shown).sqrt().recip() - 1.0)
}

/// The ring's shadow lies on the planet, and a lane without ice lets the Sun through.
#[test]
fn the_first_ring_throws_the_shadow_it_has() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    // From below, on the side of the Sun: nothing stands before the shadow.
    let sun = SUN.normalize();
    let mut easel = Easel::new(ctx, Vec3::new(sun.x - 0.5, sun.y, -0.45) * 1.5);
    let lane = |r: f64| (0.665..0.705).contains(&r);
    let bare = easel.picture(Some(3_000_000), |_| true);
    let even = easel.picture(Some(3_000_000), |_| false);
    let seen = easel.picture(Some(3_000_000), lane);
    let (mut beside, mut inside) = ([0.0f64; 3], [0.0f64; 3]);
    let radius = crate::PLANET_DISC;
    for k in 0..bare.len() {
        let (eye, way) = (easel.frame.eye(), easel.way(k));
        let along = -eye.dot(way);
        let miss = (eye + way * along).length();
        if miss > 0.93 * radius {
            continue;
        }
        let p = eye + way * (along - (radius * radius - miss * miss).sqrt());
        if p.z > -0.005 || p.dot(sun) < 0.2 * radius {
            continue;
        }
        // Where the light has passed the ring.
        let r = (p + sun * (-p.z / sun.z)).truncate().length() as f64;
        let of = match r {
            r if (0.58..0.645).contains(&r) => &mut beside,
            r if (0.677..0.693).contains(&r) => &mut inside,
            _ => continue,
        };
        of[0] += light(bare[k]);
        of[1] += light(even[k]);
        of[2] += light(seen[k]);
    }
    let left = |of: [f64; 3], k: usize| of[k] / of[0];
    println!(
        "in the shadow {:.2} of the light, of the lane {:.2}; with the lane {:.2} and {:.2}",
        left(beside, 1),
        left(inside, 1),
        left(beside, 2),
        left(inside, 2)
    );
    assert!(
        left(beside, 1) < 0.60 && left(inside, 1) < 0.60,
        "no shadow"
    );
    assert!(left(beside, 2) < 0.60, "a lane takes the shadow beside it");
    let deep = 1.0 - left(beside, 2);
    assert!(1.0 - left(inside, 2) < 0.35 * deep, "the lane is dark");
}

/// Where the Sun does not reach there is no glow beyond the planet's edge, and the planet is
/// dark but for what the ring lights.
#[test]
fn the_first_planet_has_no_glow_by_night() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let sun = SUN.normalize();
    // From the side, so half of the edge is lit.
    let mut easel = Easel::new(ctx, Vec3::new(1.6, 0.25, 0.4));
    let bare = {
        easel.renderer.bodies = false;
        easel.picture(None, |_| true)
    };
    easel.renderer.bodies = true;
    let seen = easel.picture(None, |_| true);
    let (mut glow, mut night, mut day, mut many) = (0.0f32, 0.0f32, 0.0f32, [0; 3]);
    let radius = crate::PLANET_DISC;
    for k in 0..bare.len() {
        let (eye, way) = (easel.frame.eye(), easel.way(k));
        let along = -eye.dot(way);
        let off = eye + way * along;
        let miss = off.length() / radius;
        if miss > 1.02 && miss < 1.3 && off.normalize().dot(sun) < -0.2 {
            glow = glow.max(seen[k] - bare[k]);
            many[0] += 1;
        }
        if miss < 0.97 {
            let p = off - way * (radius * radius - off.length_squared()).sqrt();
            let up = p.dot(sun) / radius;
            if up < -0.2 {
                night = night.max(seen[k]);
                many[1] += 1;
            } else if up > 0.6 {
                day = day.max(seen[k]);
                many[2] += 1;
            }
        }
    }
    println!("glow {glow}, night {night}, day {day}, of {many:?} pixels");
    assert!(many.iter().all(|n| *n > 500), "too few pixels: {many:?}");
    assert!(glow <= 1.0, "light where none falls: {glow}");
    assert!(night <= 20.0 && day > 100.0, "night {night}, day {day}");
}

/// Few enough that a pixel has about as many as with a million on a large screen.
const FEW: u32 = 140_000;

/// A number from 0 to 1 that hangs on `x` alone.
fn dice(x: f64) -> f64 {
    let z = (x.to_bits() ^ (x.to_bits() >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 32)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) as f64 / 2f64.powi(64)
}

/// A thread along the ring, with half of the ice around it and few particles, runs on: it is not
/// there at one place and gone at the next.
#[test]
fn a_thin_thread_of_the_first_ring_runs_on() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    // Nearly from above, so that a thread is as wide everywhere.
    let mut easel = Easel::new(ctx, Vec3::new(0.0, -0.7, 2.8));
    let threads = [0.60, 0.65, 0.70, 0.75, 0.80];
    let gone = |r: f64| threads.iter().any(|t| (r - t).abs() < 0.0045) && dice(r) < 0.5;
    let even = easel.picture(Some(FEW), |_| false);
    let seen = easel.picture(Some(FEW), gone);
    let (all, eye) = (easel.frame.view_proj, easel.frame.eye());
    let (mut least, mut most) = (f64::MAX, 0.0f64);
    for t in threads {
        // How much darker it is there, over some 30 pixels each.
        let mut deep = Vec::new();
        for k in 0..32 {
            let (mut a, mut b) = (0.0, 0.0);
            for i in 0..40 {
                let turn = (k as f64 + i as f64 / 40.0) / 32.0 * std::f64::consts::TAU;
                let p = Vec3::new((t * turn.cos()) as f32, (t * turn.sin()) as f32, 0.0);
                let way = (p - eye).normalize();
                let along = -eye.dot(way);
                let behind = (eye + way * along).length() < 1.05 * crate::PLANET_DISC;
                let at = all * p.extend(1.0);
                let x = (at.x / at.w * 0.5 + 0.5) * SIZE.0 as f32;
                let y = (0.5 - at.y / at.w * 0.5) * SIZE.1 as f32;
                let on = x > 0.0 && y > 0.0 && x < SIZE.0 as f32 && y < SIZE.1 as f32;
                if on && !behind {
                    let at = y as usize * SIZE.0 as usize + x as usize;
                    a += light(even[at]) - light(seen[at]);
                    b += light(even[at]);
                }
            }
            if b > 0.0 {
                deep.push((a / b, b));
            }
        }
        // Not in the planet's shadow.
        let full = deep.iter().fold(0.0f64, |x, d| x.max(d.1));
        let mut deep: Vec<f64> = deep
            .iter()
            .filter(|d| d.1 > 0.6 * full)
            .map(|d| d.0)
            .collect();
        deep.sort_by(f64::total_cmp);
        assert!(deep.len() >= 10, "only {} places", deep.len());
        let mean = deep.iter().sum::<f64>() / deep.len() as f64;
        let weak = deep.len() / 5;
        let gap = deep[..weak].iter().sum::<f64>() / weak as f64 / mean;
        println!("thread at {t}: {mean:.2} darker, {gap:.2} of that where it is weakest");
        (least, most) = (least.min(gap), most.max(mean));
        assert!(mean > 0.08, "the thread at {t} does not show");
    }
    println!("weakest {least:.2}, darkest {most:.2}");
    assert!(least > 0.77, "a thread is in pieces: {least}");
}

/// Ice that has been knocked out of the ring has the ring's own colour, and is no felt.
#[test]
fn scattered_ice_of_the_first_ring_keeps_its_colour() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx, Vec3::new(0.0, -1.5, 1.3));
    let bare = easel.colours(Some(FEW), |_| true);
    let calm = easel.colours(Some(FEW), |_| false);
    // Evenly over a band outside the ring, and none in the ring.
    easel.flown = (0..30_000)
        .map(|k| {
            let r = (0.81 + 0.63 * dice(k as f64 + 0.5)).sqrt();
            let turn = dice(k as f64 + 0.25) * std::f64::consts::TAU;
            Vec3::new((r * turn.cos()) as f32, (r * turn.sin()) as f32, 0.0)
        })
        .collect();
    let seen = easel.colours(Some(FEW), |_| true);
    let (mut ring, mut ice) = ([0.0f64; 3], [0.0f64; 3]);
    let block = |k: usize| k / SIZE.0 as usize / 8 * 1000 + k % SIZE.0 as usize / 8;
    let mut blocks = std::collections::BTreeMap::<usize, (f64, f64)>::new();
    for k in 0..bare.len() {
        let (eye, way) = (easel.frame.eye(), easel.way(k));
        let p = eye - way * (eye.z / way.z);
        let r = p.truncate().length();
        // On the near side, where nothing stands before it.
        if p.y > -0.2 {
            continue;
        }
        let of = |all: &[[f32; 3]], c: usize| light(all[k][c]) - light(bare[k][c]);
        if (0.56..0.84).contains(&r) {
            (0..3).for_each(|c| ring[c] += of(&calm, c));
        } else if (0.98..1.12).contains(&r) {
            (0..3).for_each(|c| ice[c] += of(&seen, c));
            let b = blocks.entry(block(k)).or_default();
            (b.0, b.1) = (b.0 + of(&seen, 1), b.1 + 1.0);
        }
    }
    let warm = |of: [f64; 3]| of[0] / of[2];
    let of: Vec<f64> = blocks
        .values()
        .filter(|b| b.1 == 64.0)
        .map(|b| b.0 / 64.0)
        .collect();
    let mean = of.iter().sum::<f64>() / of.len() as f64;
    let rough =
        (of.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / of.len() as f64).sqrt() / mean;
    println!(
        "red against blue {:.2} in the ring, {:.2} scattered; light {mean:.4}, uneven {rough:.3} over {} places",
        warm(ring),
        warm(ice),
        of.len()
    );
    assert!(of.len() > 100 && mean > 0.0, "nothing to be seen");
    assert!(
        (warm(ice) / warm(ring) - 1.0).abs() < 0.08,
        "another colour"
    );
}

/// Thick spray on the dark fades on all sides. It does not end along the edge of a tile or of a
/// cell of the smaller copies, and there is no dark rim around it with light beyond.
#[test]
fn spray_of_the_first_ring_fades_without_an_edge() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx, Vec3::new(0.0, -2.6, 2.2));
    // So few that a piece shines as brightly as with a million in the film of the opening.
    let few = 14_000;
    let bare = easel.picture(Some(few), |_| true);
    let (wide, high) = (SIZE.0 as usize, SIZE.1 as usize);
    let (mut worst, mut rise) = (0.0f32, 0.0f32);
    // At several places against the grid of the tiles, each a small thick cloud beside the ring.
    for k in 0..6 {
        let mid = Vec3::new(-0.25 + 0.107 * k as f32, -1.02 - 0.013 * k as f32, 0.0);
        easel.flown = (0..4_000)
            .map(|i| {
                let r = 0.02 * dice(i as f64 + 0.5).sqrt();
                let turn = dice(i as f64 + 0.25) * std::f64::consts::TAU;
                mid + Vec3::new((r * turn.cos()) as f32, (r * turn.sin()) as f32, 0.0)
            })
            .collect();
        let seen = easel.picture(Some(few), |_| true);
        let of = |x: usize, y: usize| seen[y * wide + x] - bare[y * wide + x];
        let at = easel.frame.view_proj * mid.extend(1.0);
        let i = (at.x / at.w * 0.5 + 0.5) * wide as f32;
        let j = (0.5 - at.y / at.w * 0.5) * high as f32;
        // The step from one line of pixels to the next, over 16 pixels along it.
        let step = |x: usize, y: usize, down: bool| -> f32 {
            let one = |i: usize| match down {
                true => of(x + i, y) - of(x + i, y - 1),
                false => of(x, y + i) - of(x - 1, y + i),
            };
            ((0..16).map(one).sum::<f32>() / 16.0).abs()
        };
        for y in (16..high - 32).step_by(8) {
            for x in (16..wide - 32).step_by(8) {
                // The cloud itself may have an outline.
                if (x as f32 - i).hypot(y as f32 - j) < 40.0 {
                    continue;
                }
                // Against the lines a little before and after it: only an edge stands alone.
                let across = [3, 4, 5].map(|i| step(x - i, y, false).max(step(x + i, y, false)));
                let along = [3, 4, 5].map(|i| step(x, y - i, true).max(step(x, y + i, true)));
                let most = |of: [f32; 3]| of.into_iter().fold(0.0, f32::max);
                worst = worst.max(step(x, y, false) - most(across));
                worst = worst.max(step(x, y, true) - most(along));
            }
        }
        // And outward from its middle.
        let most = (0..25).map(|k| of(i as usize + k % 5 - 2, j as usize + k / 5 - 2));
        assert!(most.fold(0.0, f32::max) > 30.0, "no spray to be seen");
        for way in 0..16 {
            let (s, c) = (way as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
            let mut least = f32::MAX;
            for r in (24..140).step_by(4) {
                let (i, j) = (i + r as f32 * c, j + r as f32 * s);
                if i < 4.0 || j < 4.0 || i + 4.0 >= wide as f32 || j + 4.0 >= high as f32 {
                    break;
                }
                let some = (0..25).map(|k| of(i as usize + k % 5 - 2, j as usize + k / 5 - 2));
                let light = some.sum::<f32>() / 25.0;
                rise = rise.max(light - least);
                least = least.min(light);
            }
        }
    }
    println!("an edge of {worst:.2}, and {rise:.2} brighter again farther out, of 255");
    assert!(worst < 1.0, "an edge in the spray: {worst}");
    assert!(rise < 2.5, "a dark rim around the spray: {rise}");
}

/// A moon in the ring, with the hole that it has around it, puts no spot of light on the clouds
/// behind: it would stand before that light itself.
#[test]
fn the_hole_around_a_moon_is_not_seen_on_the_first_planet() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    // From below, on the side of the Sun, as for the shadow.
    let sun = SUN.normalize();
    let mut easel = Easel::new(ctx, Vec3::new(sun.x - 0.5, sun.y, -0.45) * 1.5);
    let even = easel.picture(Some(3_000_000), |_| false);
    let moon = sun.with_z(0.0).normalize() * 0.68;
    let radius = 0.02;
    easel.hole = (moon, 1.4 * radius);
    let discs = [([0.0; 3], crate::PLANET_DISC), (moon.to_array(), radius)];
    let discs = discs.map(|(at, r)| (at, r, [0.5; 3]));
    easel.renderer.set_discs(&ctx.queue, &discs);
    let seen = easel.picture(Some(3_000_000), |_| false);
    let (mut most, mut many) = (0.0f32, 0);
    for k in 0..even.len() {
        let (eye, way) = (easel.frame.eye(), easel.way(k));
        let to = moon - eye;
        let clear = (to - way * to.dot(way)).length() > 1.5 * radius;
        let along = -eye.dot(way);
        let miss = (eye + way * along).length();
        let ball = crate::PLANET_DISC;
        if miss > 0.93 * ball || !clear {
            continue;
        }
        let p = eye + way * (along - (ball * ball - miss * miss).sqrt());
        // Where its light has passed the ring close to the moon.
        let q = p + sun * (-p.z / sun.z);
        if p.z < -0.005 && p.dot(sun) > 0.1 * ball && q.distance(moon) < 1.3 * radius {
            most = most.max((seen[k] - even[k]).abs());
            many += 1;
        }
    }
    println!("the clouds differ by {most:.1} of 255, on {many} pixels");
    assert!(many > 30, "only {many} pixels");
    assert!(most < 4.0, "a spot on the clouds: {most}");
}

/// Where the ring's plane cuts a moon there is no line: the ring is in rags there, and powder
/// flies before it (`stir.rs`). It was one step from the moon's bare half to the half behind the
/// sheet, along the whole of the belt.
#[test]
fn a_moon_does_not_cut_the_first_ring_along_a_line() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let sun = SUN.normalize();
    let out = sun.with_z(0.0).normalize();
    let (moon, radius) = (out * 0.70, 0.022);
    let mut easel = Easel::new(ctx, moon + out * 0.23 + Vec3::Z * 0.055);
    let mut cam = Camera::new();
    let back = out * 0.23 + Vec3::Z * 0.055;
    (cam.now.target, cam.now.distance) = (moon, back.length());
    cam.now.yaw = back.y.atan2(back.x);
    cam.now.pitch = (back.z / back.length()).asin();
    let was = easel.frame;
    easel.frame = super::tests::seen_from(&cam, SIZE);
    (easel.frame.intensity, easel.frame.exposure) = (was.intensity, was.exposure);
    easel.hole = (moon, radius);
    let discs = [([0.0; 3], crate::PLANET_DISC), (moon.to_array(), radius)];
    let discs = discs.map(|(at, r)| (at, r, [0.10; 3]));
    // A dark one, against which the ring stands out.
    easel.renderer.set_discs(&ctx.queue, &discs);
    let still = easel.picture(Some(3_000_000), |_| false);
    // Inwards through the ring, a quarter as fast as the ring goes round.
    let round = [-moon.y, moon.x].map(|x| (x / moon.length().powf(1.5)) as f64);
    let speed = [
        round[0] - 0.25 * out.x as f64,
        round[1] - 0.25 * out.y as f64,
    ];
    easel.renderer.set_flows(&ctx.queue, &[speed], 3.3);
    let stirred = easel.picture(Some(3_000_000), |_| false);
    let (view, eye) = (easel.frame.view_proj, easel.frame.eye());
    let seen = |p: Vec3| {
        let c = view * p.extend(1.0);
        let (x, y) = (0.5 + 0.5 * c.x / c.w, 0.5 - 0.5 * c.y / c.w);
        (x * SIZE.0 as f32, y * SIZE.1 as f32)
    };
    // On how much of the belt the strongest step near by is right on the line.
    let line = |all: &[f32]| {
        let (mut on, mut many) = (0, 0);
        for k in 0..720 {
            let (s, c) = (k as f32 * std::f32::consts::TAU / 720.0).sin_cos();
            let n = Vec3::new(c, s, 0.0);
            let p = moon + n * radius;
            if n.dot((eye - p).normalize()) < 0.3 {
                continue;
            }
            let (x, y) = seen(p);
            let of = |d: i32| all[(y as i32 + d) as usize * SIZE.0 as usize + x as usize];
            let step = |d: i32| (of(d + 1) - of(d - 1)).abs();
            let best = (-9..=9).max_by(|a, b| step(*a).total_cmp(&step(*b)));
            let best = best.expect("some");
            on += (best.abs() <= 1 && step(best) >= 8.0) as u32;
            many += 1;
        }
        on as f32 / many as f32
    };
    let (before, now) = (line(&still), line(&stirred));
    println!("a line on {before:.2} of the belt without, {now:.2} with");
    assert!(
        before > 0.6,
        "the test sees no line where there is one: {before}"
    );
    assert!(now < 0.35, "a line along the belt: {now}");
}

/// Around a moon another shader draws the ring than elsewhere, each on tiles of its own
/// (`ring_tile`). Farther off than a moon's reach the ring is as it is without all that, and no
/// tile of it is missing or there twice.
#[test]
fn a_moon_leaves_the_first_ring_alone_farther_off() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let out = SUN.with_z(0.0).normalize();
    let (moon, radius) = (out * 0.70, 0.022);
    let eye = moon + out * 0.7 + Vec3::Z * 0.45;
    let mut easel = Easel::new(ctx, eye);
    let mut cam = Camera::new();
    let back = eye - moon;
    (cam.now.target, cam.now.distance) = (moon, back.length());
    cam.now.yaw = back.y.atan2(back.x);
    cam.now.pitch = (back.z / back.length()).asin();
    let was = easel.frame;
    easel.frame = super::tests::seen_from(&cam, SIZE);
    (easel.frame.intensity, easel.frame.exposure) = (was.intensity, was.exposure);
    easel.hole = (moon, radius);
    let discs = [([0.0; 3], crate::PLANET_DISC), (moon.to_array(), radius)];
    let discs = discs.map(|(at, r)| (at, r, [0.10; 3]));
    easel.renderer.set_discs(&ctx.queue, &discs);
    let still = easel.picture(Some(3_000_000), |_| false);
    easel.renderer.set_flows(&ctx.queue, &[[0.3, -0.2]], 3.3);
    let stirred = easel.picture(Some(3_000_000), |_| false);
    let (mut near, mut most, mut seen) = (0.0f32, 0.0f32, 0);
    for (k, (a, b)) in still.iter().zip(&stirred).enumerate() {
        let (d, to) = (easel.way(k), moon - eye);
        let off = (a - b).abs();
        if (to - d * to.dot(d)).length() < 8.0 * radius {
            near = near.max(off);
        } else {
            most = most.max(off);
            seen += (*a > 20.0) as u32;
        }
    }
    println!("{near} of 255 near the moon, {most} on {seen} pixels of the ring farther off");
    assert!(near > 20.0, "it does nothing: {near}");
    assert!(seen > 5000, "only {seen} pixels of the ring farther off");
    assert!(most <= 1.0, "it changes the ring farther off: {most}");
}
