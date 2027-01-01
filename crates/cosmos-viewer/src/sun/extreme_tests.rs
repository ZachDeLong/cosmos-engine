//! The grade "Extreme", measured on the card as the others are.

use super::*;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const WINDOW: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: Depth = Depth {
    format: wgpu::TextureFormat::Depth32Float,
    compare: wgpu::CompareFunction::GreaterEqual,
};
const TAN: f64 = 0.344_327_6;

/// Coarse, so that a test is quick on any card.
const SMALL: Grade = Grade {
    map: 1024,
    grains: 1024,
    ..Grade::PLAIN
};
const QUICK: Finish = Finish {
    samples: 1,
    ..Finish::LIVE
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

/// A star to look at with this grade, without a window.
struct Stage<'a> {
    card: Card<'a>,
    pipes: &'a Pipes,
    sun: Sun,
    extreme: Extreme,
    size: (u32, u32),
    window: wgpu::TextureView,
    shown: wgpu::Texture,
}

fn pipes(ctx: &cosmos_gpu::GpuContext) -> Pipes {
    Pipes::new(&ctx.device, &ctx.queue, HDR, DEPTH)
}

impl<'a> Stage<'a> {
    fn new(
        ctx: &'a cosmos_gpu::GpuContext,
        pipes: &'a Pipes,
        star: Star,
        finish: Finish,
        size: (u32, u32),
    ) -> Self {
        let card = (&ctx.device, &ctx.queue);
        let window = ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: WINDOW,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            extreme: Extreme::new(card, pipes, HDR, DEPTH, WINDOW, (&star, &|| {}), finish),
            sun: Sun::new(card.0, card.1, pipes, star, SMALL),
            card,
            pipes,
            size,
            window: window.create_view(&Default::default()),
            shown: window,
        }
    }

    /// The light of every pixel from above a place by longitude, latitude and
    /// height in radii, tipped up by degrees: the last sample of the picture.
    fn draw(
        &mut self,
        (lon, lat, high, tip): (f64, f64, f64, f64),
        minutes: f64,
        eye: f64,
        eruption: Option<&Eruption>,
    ) -> Vec<DVec3> {
        let back = place(lon, lat);
        let (sn, cs) = tip.to_radians().sin_cos();
        let right = DVec3::Z.cross(back).normalize();
        let up = back.cross(right) * cs + back * sn;
        let tan = [TAN * self.size.0 as f64 / self.size.1 as f64, TAN];
        let now = Moment {
            view: View {
                right,
                up,
                tan,
                size: self.size,
                clip: endless(right, up, tan, 0.1),
                unit: 1.0,
            },
            middle: back * -(self.sun.star.radius * (1.0 + high)),
            minutes,
            eye,
            light: Some(1.0),
            outshine: 1.0,
        };
        Extreme::paint_ahead(self.card, self.pipes, &mut self.sun, &now);
        self.extreme.picture(
            self.card,
            self.pipes,
            &mut self.sun,
            &|_| now,
            eruption.map(std::slice::from_ref).unwrap_or_default(),
            &mut |enc, hdr, _, _| drop(paint_pass(enc, "black", &[hdr], None, true)),
            None,
            &self.window,
        );
        let one = &self.extreme.frame.as_ref().expect("drawn").one_texture;
        self.copy(one)
            .iter()
            .map(|p: &[u8; 8]| DVec3::from_array([0, 2, 4].map(|i| half([p[i], p[i + 1]]))))
            .collect()
    }

    /// How far each pixel of the finished picture is up the scale of colours that SDO's
    /// pictures at 304 A have, from black over ember and gold to white.
    fn on_the_scale(&self) -> Vec<f64> {
        // Red, green and blue together at 17 places of it, from one of these pictures.
        const SCALE: [f64; 17] = [
            0.0, 48.0, 96.0, 144.0, 193.0, 240.0, 287.0, 336.0, 383.0, 433.0, 480.0, 527.0, 576.0,
            624.0, 672.0, 720.0, 765.0,
        ];
        let place = |p: &[u8; 4]| {
            let sum = p[..3].iter().map(|c| f64::from(*c)).sum::<f64>();
            let k = SCALE.iter().rposition(|s| *s <= sum).unwrap_or(0).min(15);
            (k as f64 + (sum - SCALE[k]) / (SCALE[k + 1] - SCALE[k])) / 16.0
        };
        self.copy(&self.shown).iter().map(place).collect()
    }

    fn copy<const N: usize>(&self, from: &wgpu::Texture) -> Vec<[u8; N]> {
        let (device, queue) = self.card;
        let mut enc = device.create_command_encoder(&Default::default());
        let c = crate::bench::encode_capture(device, &mut enc, from);
        queue.submit([enc.finish()]);
        (c.buffer.slice(..)).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = c.buffer.slice(..).get_mapped_range().expect("mapped");
        data.chunks(c.row as usize)
            .flat_map(|row| row.as_chunks::<N>().0[..self.size.0 as usize].to_vec())
            .collect()
    }
}

/// With the eye's view the edge is as dark as the Sun's was measured to be. The light of
/// helium at 304 A has no dark edge: in three pictures of SDO (15 December 2019, 10 February
/// 2022 and 8 August 2024) the ring from 0.93 to 0.98 of the radius is 0.98, 1.12 and 0.89
/// times as bright as the middle, on the scale on which they are shown.
#[test]
fn the_edge_is_dark() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut star = Star::sun();
    star.spots.clear();
    star.contrast = 0.0;
    let n = 384u32;
    let pipes = pipes(ctx);
    let mut stage = Stage::new(ctx, &pipes, star, QUICK, (n, n));
    let from = (20.0, 10.0, 2.35, 0.0);
    let ring = |p: &[f64], r: f64, from: f64, to: f64| {
        let (mut sum, mut count) = (0.0, 0.0);
        for (i, c) in p.iter().enumerate() {
            let at = |k: usize| k as f64 + 0.5 - n as f64 / 2.0;
            let off = at(i % n as usize).hypot(at(i / n as usize)) / r;
            if (from..to).contains(&off) {
                sum += c;
                count += 1.0;
            }
        }
        sum / count
    };
    let p = stage.draw(from, 3.0, 1.0, None);
    let p: Vec<f64> = p.iter().map(|c| c.dot(Y)).collect();
    let r = stage.sun.disc;
    let full = ring(&p, r, 0.0, 0.05);
    let mut most: f64 = 0.0;
    for k in 0..48 {
        let off = k as f64 / 50.0;
        let away = 3.35f64;
        let slant = (off / (1.0 - 1.0 / (away * away)).sqrt() / away)
            .atan()
            .sin()
            * away;
        let mu = (1.0 - slant * slant).max(0.0).sqrt();
        let allen = 0.3 + 0.93 * mu - 0.23 * mu * mu;
        most = most.max((ring(&p, r, off, off + 0.01) / full - allen).abs());
    }
    eprintln!("edge: at most {most:.3} from Allen");
    assert!(most < 0.05, "{most}");
    stage.draw(from, 3.0, 0.0, None);
    let p = stage.on_the_scale();
    let share = ring(&p, r, 0.93, 0.98) / ring(&p, r, 0.0, 0.3);
    eprintln!("edge through the filter: {share:.2} of the middle");
    assert!((0.8..1.25).contains(&share), "{share}");
}

/// The same star, eruption and time are the same picture, whatever was drawn
/// before, and there is a number in every pixel.
#[test]
fn the_same_time_gives_the_same_picture() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let pipes = pipes(ctx);
    let size = (240, 136);
    let several = Finish {
        samples: 3,
        gas: 1.0,
        ..QUICK
    };
    for (star, finish) in [
        (Star::sun(), QUICK),
        (Star::sun(), several),
        (Star::half(), QUICK),
    ] {
        let make = || Stage::new(ctx, &pipes, star.clone(), finish, size);
        let (mut a, mut b) = (make(), make());
        let e = Eruption::over(&star, 0, 9.0, 1.0);
        for (from, eruption) in [
            ((7.5, -4.5, 9000.0, 0.0), None),
            ((7.5, -4.5, 30.0, 0.0), None),
            ((7.5, -4.5, 2.35, 0.0), Some(&e)),
            ((7.5, -4.5, 0.085, 64.0), None),
            ((7.5, -22.0, 0.2, 60.0), Some(&e)),
            ((7.5, -4.5, 0.05, 100.0), Some(&e)),
        ] {
            for k in 0..5 {
                a.draw(from, 15.0 + 1.3 * k as f64, 0.0, eruption);
            }
            for eye in [0.0, 1.0] {
                let p = a.draw(from, 21.3, eye, eruption);
                let q = b.draw(from, 21.3, eye, eruption);
                assert!(p.iter().all(|c| c.is_finite()), "{from:?}, {eye}");
                let most = p.iter().zip(&q).map(|(a, b)| (*a - *b).abs().max_element());
                let most = most.fold(0.0, f64::max);
                assert!(most < 2e-3, "{from:?}, {eye}: apart by {most}");
                assert!(p.iter().any(|c| c.x > 0.0), "{from:?}: nothing there");
            }
        }
    }
}

/// How unevenly the light of small squares of the picture changes in a row of pictures of
/// 384 x 216, over that light: on average, at worst, and where. The squares are soft, each
/// half over the next: with a hard side the small bright loops of a region counted as a
/// flicker when they went over it.
fn flicker(frames: &[Vec<f64>]) -> (f64, f64, (usize, usize)) {
    let part = |k: usize| {
        ((k as f64 + 0.5) * std::f64::consts::PI / 16.0)
            .sin()
            .powi(2)
            / 8.0
    };
    let squares: Vec<Vec<f64>> = (frames.iter())
        .map(|p| {
            let square = |i: usize| {
                let (x, y) = (i % 47 * 8, i / 47 * 8);
                let light = |k: usize| p[(y + k / 16) * 384 + x + k % 16];
                (0..256)
                    .map(|k| light(k) * part(k % 16) * part(k / 16))
                    .sum()
            };
            (0..47 * 26).map(square).collect()
        })
        .collect();
    let (mut sum, mut worst, mut at, mut count) = (0.0, 0.0f64, (0, 0), 0.0);
    for three in squares.windows(3) {
        for (i, b) in three[1].iter().enumerate() {
            let (a, c) = (three[0][i], three[2][i]);
            let bump = (a - 2.0 * b + c).abs() / b.max(0.2);
            if bump > worst {
                (worst, at) = (bump, (i % 47, i / 47));
            }
            sum += bump;
            count += 1.0;
        }
    }
    (sum / count, worst, at)
}

/// Nothing flickers when the camera moves by parts of a pixel, with one sample
/// a pixel, measured as for the other grades. There is more contrast, so a
/// little more is allowed.
#[test]
fn a_slow_camera_sees_no_shimmer() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let pipes = pipes(ctx);
    let mut stage = Stage::new(ctx, &pipes, Star::sun(), QUICK, (384, 216));
    // One part alone, to find out where it comes from.
    if let Ok(only) = std::env::var("COSMOS_SHIMMER") {
        let one = |name: &str| only.contains(name) as u32 as f32;
        stage.extreme.shares.jets = one("jets");
        stage.extreme.shares.clouds = one("clouds");
        stage.extreme.shares.corona = one("corona");
        stage.extreme.shares.loops = one("loops");
        stage.extreme.shares.light = one("light");
    }
    for (high, tip) in [(2.35, 0.0), (0.6, 0.0), (0.12, 0.0), (0.085, 50.0)] {
        let step = (0.25 * 2.0 * TAN * high / 216.0f64).to_degrees();
        let mut frames: Vec<Vec<f64>> = (0..5)
            .map(|k| {
                let from = (-40.0 + step * k as f64, 8.0, high, tip);
                let p = stage.draw(from, 9.0, 0.0, None);
                p.iter().map(|c| c.dot(Y)).collect()
            })
            .collect();
        let (usual, worst, at) = flicker(&frames);
        eprintln!("high {high}: usual {usual:.5}, worst {worst:.4} at {at:?}");
        if std::env::var_os("COSMOS_SHIMMER").is_some() {
            continue;
        }
        assert!(usual < 0.004 && worst < 0.10, "{high}: {usual}, {worst}");
        // It would be noticed if a thread one pixel wide and twelve long were gone in one of
        // the pictures.
        for x in 186..198 {
            frames[2][108 * 384 + x] = 0.0;
        }
        let (_, gone, _) = flicker(&frames);
        eprintln!("high {high}: {gone:.4} with a thread that goes out");
        assert!(gone > 0.10, "{high}: {gone} is not noticed");
    }
}

/// The card counts the minutes of the ground from new after 25 days, and nothing is seen of
/// it: neither from afar nor where the grains are to be seen.
#[test]
fn the_ground_goes_on_when_its_minutes_begin_anew() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut star = Star::sun();
    star.spots.clear();
    star.flares = false;
    let pipes = pipes(ctx);
    let mut stage = Stage::new(ctx, &pipes, star, QUICK, (384, 216));
    let shares = &mut stage.extreme.shares;
    (shares.jets, shares.clouds, shares.corona) = (0.0, 0.0, 0.0);
    (shares.loops, shares.light) = (0.0, 0.0);
    for high in [2.35, 0.6, 0.03] {
        let mut at = |minutes: f64| {
            let p = stage.draw((20.0, 10.0, high, 0.0), minutes, 0.0, None);
            p.iter().map(|c| c.dot(Y)).collect::<Vec<f64>>()
        };
        let age = crate::sun::AGE;
        let [before, last, first, later] =
            [age - 0.03, age - 0.01, age + 0.01, age + 9.0].map(&mut at);
        let apart = |a: &[f64], b: &[f64]| {
            let sum: f64 = a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum();
            sum / a.iter().sum::<f64>()
        };
        let (usual, over) = (apart(&before, &last), apart(&last, &first));
        let nine = apart(&first, &later);
        eprintln!("high {high}: {usual:.5} usually, {over:.5} over it, {nine:.4} in 9 minutes");
        assert!(over < 2.0 * usual + 0.002, "{high}: {over} against {usual}");
        assert!(nine > 5.0 * over, "{high}: nothing moves");
    }
}

/// An eruption starts slowly, never sinks, and is gone at its end.
#[test]
fn eruptions_rise() {
    let star = Star::sun();
    let e = Eruption::over(&star, 0, 100.0, 1.0);
    let mut last = e.top(0.0);
    for k in 1..340 {
        let top = e.top(k as f64 * 0.1);
        assert!(top > last, "sinks at {k}");
        last = top;
    }
    let speed = |t: f64| (e.top(t + 0.5) - e.top(t - 0.5)) * 1e3 / 60.0;
    assert!(speed(1.0) < 60.0, "{} km/s at first", speed(1.0));
    assert!((400.0..500.0).contains(&speed(20.0)), "{}", speed(20.0));
    assert!(!e.seen(99.9) && e.seen(100.0) && !e.seen(100.0 + rope::LASTS));
}

/// The rope of one that comes by itself rises out of nothing before its light goes up, and
/// nothing of a flare jumps from one picture to the next.
#[test]
fn what_comes_by_itself_does_not_jump() {
    let star = Star::sun_in(Activity::Very);
    let dt = 1.0 / 60.0;
    for e in rhythm::list(&star, 0.0, 2000.0)
        .iter()
        .map(Eruption::listed)
    {
        let mut last: Option<[[f32; 4]; 7]> = None;
        for k in 0..350 * 6 {
            let since = -60.0 + k as f64 / 6.0;
            let rows = e.rows(&star, since);
            let next = e.rows(&star, since + dt);
            for (row, name) in [(3, "ribbons"), (5, "loops"), (6, "ground")] {
                for j in 0..3 {
                    // The minutes themselves go on.
                    let by = (rows[row][j] - next[row][j]).abs();
                    let most = if (row, j) == (5, 1) || (row, j) == (3, 1) {
                        0.2
                    } else {
                        0.06
                    };
                    assert!(by < most, "{name} {j} by {by} at {since}: {e:?}");
                }
            }
            last = Some(rows);
        }
        let last = last.expect("rows");
        assert!(last[3][2] < 1e-3 && last[6][0] < 1e-3, "{e:?}: {last:?}");
        if e.rope {
            let first = (-20..0)
                .find(|k| e.seen(e.began + *k as f64))
                .expect("seen before");
            let glow = e.axis(&star, first as f64);
            let most = glow
                .iter()
                .skip(1)
                .step_by(3)
                .map(|r| r[3])
                .fold(0.0, f32::max);
            assert!(most < 0.02 && first < -15, "{most} at {first}");
        }
    }
}

/// Most of the time a region is as good as steady, and once in a while a bundle of it lights
/// up. After a large flare more of it is lit, and the short loops before the long ones.
#[test]
fn loops_light_up_one_after_the_other() {
    let star = Star::sun_in(Activity::Very);
    let all = glows(&Above::with(&star, BUNDLES, 8), 1.0).0;
    let quiet = |m: f64| lives(&all, m, &[], &star);
    let mut near = 0;
    for k in 0..200 {
        let (a, b) = (quiet(k as f64 * 170.0), quiet(k as f64 * 170.0 + 10.0));
        for (a, b) in a.iter().zip(&b) {
            assert!(a.bright > 0.1 && a.bright < 6.0, "{a:?}");
            near += ((b.bright / a.bright - 1.0).abs() < 0.1) as usize;
        }
    }
    let share = near as f64 / (200 * all.len()) as f64;
    eprintln!("{share:.2} of the bundles are steady for ten minutes");
    assert!(share > 0.7, "{share}");
    // The surface starts over at some minute. The loops go on.
    for seam in [AGE, 3.0 * AGE] {
        let (a, b) = (quiet(seam - 1.0 / 120.0), quiet(seam + 1.0 / 120.0));
        let most = a.iter().zip(&b).map(|(a, b)| (a.bright - b.bright).abs());
        assert!(most.fold(0.0, f32::max) < 0.03, "they jump at {seam}");
        let first = quiet(seam - AGE + 100.0);
        let again = quiet(seam + 100.0);
        assert!(
            first
                .iter()
                .zip(&again)
                .any(|(a, b)| (a.bright - b.bright).abs() > 0.1)
        );
    }
    for activity in Activity::ALL {
        let star = Star::sun_in(activity);
        let all = glows(&Above::with(&star, BUNDLES, 8), 1.0).0;
        let groups = star.spots.last().expect("spots").group + 1;
        // Bundles that go up by a third or more within ten minutes, in an hour.
        let mut up = 0;
        for k in 0..600 {
            let at = |m: f64| lives(&all, 10.0 * (k as f64 * 5.0) + m, &[], &star);
            let (a, b) = (at(0.0), at(10.0));
            up += (a.iter().zip(&b))
                .filter(|(a, b)| b.bright > 1.33 * a.bright)
                .count();
        }
        eprintln!(
            "{activity:?}: {} bundles over {groups} groups, {:.1} an hour light up without a flare",
            all.len(),
            f64::from(up as u32) / 100.0
        );
    }
    // It is worked out for every picture.
    let begun = std::time::Instant::now();
    let around = rhythm::Known::default().around(&star, 5000.0).to_vec();
    let listed = begun.elapsed();
    let going_on: Vec<Eruption> = around.iter().map(Eruption::listed).collect();
    let begun = std::time::Instant::now();
    for k in 0..20 {
        std::hint::black_box(lives(&all, 5000.0 + k as f64, &going_on, &star));
    }
    let took = begun.elapsed().as_secs_f64() * 1e3 / 20.0;
    eprintln!(
        "{} bundles, {} events: {took:.2} ms a picture, the list {listed:.1?}",
        all.len(),
        around.len()
    );
    let events = rhythm::list(&star, 0.0, AGE);
    let large = events
        .iter()
        .max_by(|a, b| a.class.total_cmp(&b.class))
        .unwrap();
    let e = Eruption::listed(large);
    let peak = |long: std::ops::Range<f32>| {
        let own = |m: f64| -> f32 {
            let lives = lives(&all, large.start + m, &[e], &star);
            let some = all
                .iter()
                .zip(&lives)
                .filter(|(g, _)| long.contains(&g.long));
            some.map(|(_, l)| l.flare).sum()
        };
        (0..120)
            .max_by(|a, b| own(*a as f64).total_cmp(&own(*b as f64)))
            .unwrap()
    };
    let (short, long) = (peak(20.0..60.0), peak(150.0..260.0));
    eprintln!("short loops are brightest after {short} minutes, long ones after {long}");
    assert!(
        (3..15).contains(&short) && (18..45).contains(&long),
        "{short}, {long}"
    );
}

/// The lights of the loops come and go without a jump, although only some of
/// them fit into the list.
#[test]
fn lights_do_not_jump() {
    let star = Star::sun_in(Activity::Very);
    let all = glows(&Above::with(&star, 12, 18), 1.0).0;
    let events: Vec<Eruption> = (rhythm::list(&star, -400.0, 80.0).iter())
        .map(Eruption::listed)
        .collect();
    assert!(all.len() > LIGHTS, "{}", all.len());
    let at = |minutes: f64, lon: f64| {
        let eye = (place(lon, 12.0) * (SUN_RADIUS * 1.2)).as_vec3();
        let p = (place(14.0, 17.0) * SUN_RADIUS).as_vec3();
        let lives = lives(&all, minutes, &events, &star);
        let own: Vec<Vec4> = (events.iter())
            .flat_map(|e| e.lights(&star, minutes - e.began))
            .collect();
        let list = lights(&all, &lives, &own, eye, &star);
        assert!(list.len() <= LIGHTS);
        let one = |l: &Vec4| l.w / (1.0 + p.distance_squared(l.truncate()) / 400.0);
        list.iter().map(one).sum::<f32>()
    };
    // A flare goes up fast, but from one frame to the next as fast as before.
    let [mut before, mut last] = [at(-1.0 / 60.0, -0.01), at(0.0, 0.0)];
    let (mut most, mut jump) = (0.0f32, 0.0f32);
    for k in 1..2000 {
        let now = at(k as f64 / 60.0, k as f64 * 0.01);
        most = most.max((now - last).abs() / last.max(0.02));
        jump = jump.max((now - 2.0 * last + before).abs() / last.max(0.02));
        (before, last) = (last, now);
    }
    assert!(jump < 0.02, "jumps by {jump} in a frame");
    assert!(most < 0.10, "changes by {most} in a frame");
}

/// Where the nearest cloud is said to be there is one: the map agrees with the
/// paths it was made from.
#[test]
fn the_map_of_clouds_agrees_with_their_paths() {
    let star = Star::sun();
    let above = Above::with(&star, 0, 1);
    let map = cloud_map(&star, &above);
    let texel = std::f32::consts::FRAC_PI_2 * SUN_RADIUS as f32 / NEAR as f32;
    for row in above.paths.as_chunks::<2>().0 {
        let p = Vec3::from_slice(&row[0][..3]);
        let (face, (u, v)) = (0..6)
            .filter_map(|f| Some((f, on_face(f, p)?)))
            .find(|(_, (u, v))| u.abs() <= 1.0 && v.abs() <= 1.0)
            .expect("on a face");
        let to = |x: f32| (((x + 1.0) * 0.5 * NEAR as f32) as usize).min(NEAR as usize - 1);
        let near = map[face][to(v) * NEAR as usize + to(u)];
        assert!(near[0] < 1.5 * texel, "{near:?} at {p}");
    }
}

/// A quick card takes a second sample, a slow one less of the gas, and neither
/// goes to and fro.
#[test]
fn a_card_finds_its_pace() {
    // Milliseconds for one sample with all of the gas.
    for one in [2.0, 4.0, 4.9, 5.1, 7.0, 10.9, 14.0, 30.0, 200.0] {
        let mut f = Finish::LIVE;
        let took = |f: &Finish| f.samples as f64 * one * (0.4 + 0.6 * (f.gas as f64 / 0.5).powi(2));
        let changes = (0..30).filter(|_| f.pace(took(&f), 11.0)).count();
        assert!(changes <= 4, "{one}: {changes} changes, ends with {f:?}");
        assert!(!f.pace(took(&f), 11.0), "{one}: goes on for ever");
        assert_eq!(f.samples, if one < 4.95 { 2 } else { 1 }, "{one}");
        assert!(took(&f) <= 11.0 || f.gas <= 0.25, "{one}: {f:?}");
    }
}

/// Eruptions of all kinds and sizes, each its own.
fn many() -> impl Iterator<Item = Eruption> {
    (0..36).map(|k| {
        let star = Star::sun();
        let mut e = Eruption::over(&star, k % 10, 0.0, 0.7 + 0.04 * (k % 10) as f64);
        e.own = 0.77 * k as f64 + 0.31;
        e.of_kind([Kind::Leaves, Kind::Falls, Kind::Jet][k % 3])
    })
}

/// Nothing of an eruption ends in the air, over its whole life: both feet are in the ground,
/// a thread has no light where it ends, a piece that falls is there until it lands. And
/// nothing jumps from one picture to the next.
#[test]
fn no_part_of_an_eruption_is_cut() {
    assert!(shape::runs_out(0.0) == 0.0 && shape::runs_out(1.0) == 0.0);
    for k in 0..1000 {
        let one = |k: i32| shape::runs_out(k as f32 / 1000.0);
        assert!((one(k + 1) - one(k)).abs() < 0.01, "a step at {k}");
    }
    let star = Star::sun();
    let place = |row: &[f32; 4]| DVec3::new(row[0].into(), row[1].into(), row[2].into());
    let dt = 1.0 / 60.0;
    let mut moves: f64 = 0.0;
    for e in many() {
        for k in 0..rope::LASTS as i32 {
            let t = k as f64 + 0.37;
            let (now, next) = (e.axis(&star, t), e.axis(&star, t + dt));
            for foot in [&now[0], &now[now.len() - 3]] {
                let deep = star.radius - place(foot).length();
                assert!(deep > 3.0, "{e:?} at {t}: a foot is {deep} Mm deep");
            }
            for (a, b) in now.iter().zip(&next).step_by(3) {
                assert!(a[3] > 0.0 && a.iter().all(|x| x.is_finite()));
                moves = moves.max(place(a).distance(place(b)));
            }
            // It is lit as softly from one point of it to the next.
            let glow = |i: usize| now[3 * i + 1][3] as f64;
            let most = (0..rope::AXIS).map(glow).fold(0.0, f64::max);
            for i in 1..rope::AXIS {
                let by = (glow(i) - glow(i - 1)).abs();
                assert!(by <= 0.25 * most, "{e:?} at {t}: {by} of {most} at {i}");
            }
        }
        // It comes out of nothing and goes into nothing.
        for t in [0.0, rope::LASTS - 1e-6] {
            let light = |row: &[f32; 4]| row[3] as f64;
            let rows = e.axis(&star, t);
            let most = rows.iter().skip(1).step_by(3).map(light);
            assert!(most.fold(0.0, f64::max) < 1e-3, "{e:?} at {t}");
            assert!(e.strong(t) < 1e-3 && e.dazzles(t) < 1e-3);
        }
        let ways = e.pieces(&star);
        let mut land = 0;
        for way in ways.as_chunks::<{ rope::FALLS }>().0 {
            let (from, to) = (way[2][3], way[3][3]);
            if to < from {
                continue;
            }
            land += 1;
            let end = place(&way[rope::FALLS - 1]).length() - star.radius;
            assert!(end.abs() < 0.5, "{e:?}: a piece ends {end} Mm high");
            // The ground has stopped to glow there before the eruption is over.
            assert!(
                f64::from(to) + 1.6 < rope::LASTS,
                "{e:?}: one lands at {to}"
            );
        }
        // Those that do not land in time are never shown.
        assert!(land > 500, "{e:?}: only {land} come down");
    }
    eprintln!("a picture later a rope is at most {moves:.2} Mm further");
    assert!(moves < 2.0);
}

/// How much of the light of an eruption ends on one line, straight or along a height over
/// the edge of the star: the share of all places where the light reaches that line at which
/// threads run across it and are gone behind it. Threads that run along a line end at
/// nothing. `light`: what the eruption adds to each pixel, `high`: how many pixels over the
/// edge of the star that is.
fn cut(light: &[f64], high: &[f64], wide: usize) -> f64 {
    /// Places in a line, three pixels each, that a cut has at least.
    const MANY: usize = 30;
    let tall = light.len() / wide;
    let at = |a: &[f64], x: f64, y: f64| {
        let x = (x.round().max(0.0) as usize).min(wide - 1);
        a[(y.round().max(0.0) as usize).min(tall - 1) * wide + x]
    };
    let near = |a: &[f64], n: i32, most: bool| -> Vec<f64> {
        let one = |i: usize| {
            let (x, y) = ((i % wide) as f64, (i / wide) as f64);
            let all = (-n..=n).flat_map(|v| (-n..=n).map(move |u| (f64::from(u), f64::from(v))));
            let all = all.map(|(u, v)| at(a, x + u, y + v));
            if most {
                all.fold(0.0, f64::max)
            } else {
                all.sum::<f64>() / f64::from((2 * n + 1) * (2 * n + 1))
            }
        };
        (0..a.len()).map(one).collect()
    };
    let slope = |a: &[f64], i: usize| {
        let (x, y) = ((i % wide) as f64, (i / wide) as f64);
        let x = at(a, x + 1.0, y) - at(a, x - 1.0, y);
        (
            0.5 * x,
            0.5 * (at(a, (i % wide) as f64, y + 1.0) - at(a, (i % wide) as f64, y - 1.0)),
        )
    };
    // What is very bright counts as bright, and what is on the star not at all.
    let seen: Vec<f64> = (light.iter().zip(high))
        .map(|(l, h)| if *h > 5.0 { l / (0.1 + l) } else { 0.0 })
        .collect();
    let slopes: Vec<_> = (0..seen.len()).map(|i| slope(&seen, i)).collect();
    // Which way the light changes around a pixel, whichever its sign.
    let of = |f: &dyn Fn((f64, f64)) -> f64| {
        near(&slopes.iter().map(|s| f(*s)).collect::<Vec<_>>(), 2, false)
    };
    let (xx, yy, xy) = (of(&|s| s.0 * s.0), of(&|s| s.1 * s.1), of(&|s| s.0 * s.1));
    let (soft, most) = (near(&seen, 1, false), near(&seen, 1, true));
    let mut worst: f64 = 0.0;
    for k in 0..37 {
        let (sn, cs) = (k as f64 * 10.0).to_radians().sin_cos();
        // For each line: where along it there is light, and where that ends.
        let mut lines =
            std::collections::HashMap::<i32, [std::collections::HashSet<i32>; 2]>::new();
        for i in 0..seen.len() {
            let (x, y) = ((i % wide) as f64, (i / wide) as f64);
            let side = x
                .min(wide as f64 - 1.0 - x)
                .min(y)
                .min(tall as f64 - 1.0 - y);
            if high[i] < 10.0 || side < 8.0 {
                continue;
            }
            let (nx, ny, line, along) = if k < 36 {
                (cs, sn, x * cs + y * sn, y * cs - x * sn)
            } else {
                let (a, b) = slope(high, i);
                let l = a.hypot(b).max(1e-9);
                let way = (y - 0.5 * tall as f64).atan2(x - 0.5 * wide as f64);
                (a / l, b / l, high[i], 100.0 * way)
            };
            let inside = at(&soft, x - 2.0 * nx, y - 2.0 * ny);
            if inside < 0.2 {
                continue;
            }
            let there = lines.entry((0.5 * line).floor() as i32).or_default();
            let along = (along / 3.0).floor() as i32;
            there[0].insert(along);
            let behind = |far: f64| at(&most, x + far * nx, y + far * ny);
            let [a, b, c] = [&xx, &yy, &xy].map(|a| at(a, x - 5.0 * nx, y - 5.0 * ny));
            let across = a * ny * ny + b * nx * nx - 2.0 * c * nx * ny;
            if behind(2.5).max(behind(5.0)) < 0.15 * inside && across > 0.55 * (a + b) {
                there[1].insert(along);
            }
        }
        for [all, ends] in lines.values() {
            worst = worst.max(ends.len() as f64 / all.len().max(MANY) as f64);
        }
    }
    worst
}

/// The same in pictures, from outside and from low over the ground, for many eruptions at
/// many moments: nowhere does its light end along a line, as it does if one cuts it.
#[test]
fn no_picture_of_an_eruption_has_a_cut_edge() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let pipes = pipes(ctx);
    let (w, h) = (320usize, 200usize);
    let mut stage = Stage::new(ctx, &pipes, Star::sun(), QUICK, (w as u32, h as u32));
    let (mut worst, mut seen, mut found_cuts) = (0.0, 0, 0);
    for (k, mut e) in many().enumerate() {
        e.at = place(0.0, 0.0);
        e.along = [DVec3::Z, DVec3::Y, (DVec3::Y + DVec3::Z).normalize()][(k / 3) % 3];
        for from in [
            // Beside the edge, from afar, and before the eye, low over the ground.
            (78.0, 6.0, 1.9, 0.0),
            (3.0, -24.0, 0.08, 97.0),
            (-4.0, -17.0, 0.12, 104.0),
        ] {
            let t = [8.0, 13.0, 19.0, 26.0, 37.0][(k + from.0 as usize) % 5];
            let without = stage.draw(from, e.began + t, 0.0, None);
            let with = stage.draw(from, e.began + t, 0.0, Some(&e));
            // How many pixels over the edge each one is.
            let (lon, lat, up, tip): (f64, f64, f64, f64) = from;
            let back = place(lon, lat);
            let (sn, cs) = tip.to_radians().sin_cos();
            let right = DVec3::Z.cross(back).normalize();
            let top = back.cross(right) * cs + back * sn;
            let ahead = top.cross(right);
            let edge = (1.0 / (1.0 + up)).asin();
            let px = 2.0 * TAN / h as f64;
            let high: Vec<f64> = (0..w * h)
                .map(|i| {
                    let x = (i % w) as f64 + 0.5 - 0.5 * w as f64;
                    let y = 0.5 * h as f64 - (i / w) as f64 - 0.5;
                    let dir = (ahead + (right * x + top * y) * px).normalize();
                    (dir.dot(-back).clamp(-1.0, 1.0).acos() - edge) / px
                })
                .collect();
            let light: Vec<f64> = (with.iter().zip(&without))
                .map(|(a, b)| (*a - *b).abs().dot(Y))
                .collect();
            let area = light
                .iter()
                .zip(&high)
                .filter(|(l, h)| **l > 0.05 && **h > 25.0);
            let area = area.count();
            if area < 400 {
                continue;
            }
            seen += 1;
            let found = cut(&light, &high, w);
            // The same with a cut through the middle of what there is, along a height.
            let mut heights: Vec<f64> = (light.iter().zip(&high))
                .filter(|(l, h)| **l > 0.05 && **h > 25.0)
                .map(|(_, h)| *h)
                .collect();
            heights.sort_by(f64::total_cmp);
            let mid = heights[heights.len() / 2];
            let half: Vec<f64> = (light.iter().zip(&high))
                .map(|(l, h)| if *h > mid { 0.0 } else { *l })
                .collect();
            let made = cut(&half, &high, w);
            found_cuts += (made > 0.6) as i32;
            if found > worst {
                worst = found;
                eprintln!(
                    "{:?} {k} {from:?} at {t}: {found:.2}, cut {made:.2}",
                    e.kind
                );
            }
        }
    }
    eprintln!("{seen} pictures, at most {worst:.2}; cut on purpose {found_cuts} are found");
    assert!(seen > 40, "{seen}");
    assert!(worst < 0.6, "{worst}");
    // Not each: many are small, or lie in the view so that few threads cross the line. But
    // what cuts one picture cuts many.
    assert!(
        3 * found_cuts > seen,
        "only {found_cuts} of {seen} cuts are found"
    );
}

/// All the time loops swing by 0.17 Mm on average, as measured. Beside an eruption some go
/// aside by a few Mm, and half an hour or so later they are at rest again.
#[test]
fn loops_swing_as_measured() {
    let star = Star::sun_in(Activity::Very);
    let all = glows(&Above::with(&star, BUNDLES, EACH), 1.0).0;
    let step = 1.0 / 60.0;
    let most = |from: f64, to: f64, going_on: &[Eruption], pace: f64| -> Vec<f32> {
        let mut most = vec![0.0f32; all.len()];
        let mut m = from;
        while m < to {
            let now = swing::swings(&all, m, going_on, &star, pace);
            most.iter_mut()
                .zip(now)
                .for_each(|(a, b)| *a = a.max(b.abs()));
            m += 6.0 * step;
        }
        most
    };
    let calm = most(100.0, 112.0, &[], 0.0);
    let mean = calm.iter().sum::<f32>() / calm.len() as f32;
    assert!((0.14..0.20).contains(&mean), "{mean} Mm");
    assert!(calm.iter().all(|a| (0.03..0.45).contains(a)));
    let e = Eruption::over(&star, 0, 100.0, 1.0);
    let first = most(100.0, 125.0, &[e], 1.0);
    let mut large: Vec<f32> = first.iter().copied().filter(|a| *a > 0.6).collect();
    large.sort_by(f32::total_cmp);
    let later = most(165.0, 175.0, &[e], 1.0);
    let rest = later.iter().fold(0.0f32, |a, b| a.max(*b));
    eprintln!(
        "{} of {} loops swing: half of them over {:.1} Mm, most {:.1}; an hour later {rest:.2}",
        large.len(),
        all.len(),
        large[large.len() / 2],
        large.last().unwrap()
    );
    assert!(large.len() > 8 && *large.last().unwrap() < 10.0);
    assert!((0.8..5.0).contains(&large[large.len() / 2]));
    assert!(rest < 0.8, "{rest}");
    // Nothing jumps: not at the first push either. A swing of 5 Mm in 3 minutes is 10 Mm a minute.
    let mut last = swing::swings(&all, 100.0, &[e], &star, 1.0);
    for k in 1..60 * 30 {
        let now = swing::swings(&all, 100.0 + k as f64 * step, &[e], &star, 1.0);
        for (a, b) in now.iter().zip(&last) {
            assert!((a - b).abs() < 0.35, "{a} after {b}, second {k}");
        }
        last = now;
    }
    // In a time that runs fast it would flicker, and is not there.
    let fast = most(100.0, 125.0, &[e], 16.0);
    assert!(fast.iter().all(|a| *a == 0.0));
    // The minutes begin anew without a jump.
    let [a, b] = [AGE - 1e-6, AGE].map(|m| swing::swings(&all, m, &[], &star, 1.0));
    assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-3));
}

/// What an eruption throws out goes on outward. It bends and turns as it grows, but does not
/// wave: no point of the middle of its rope goes to a side and comes back.
#[test]
fn an_eruption_does_not_wave() {
    let star = Star::sun();
    let (mut turns, mut points, mut wave) = (0, 0, 0);
    for k in 0..12 {
        let mut e = Eruption::new(place(10.0, 12.0), DVec3::Z, 0.0, 1.0);
        e.own = 0.37 + 1.61 * f64::from(k);
        let side = e.at.cross(e.along);
        let at = |m: f64| -> Vec<f64> {
            let axis = e.axis(&star, m);
            let one = |i: usize| {
                let p = Vec3::from_slice(&axis[3 * i][..3]).as_dvec3();
                // By how high it is: that it is drawn out as a whole is no waving.
                p.dot(side) / e.top(m)
            };
            (1..8).map(|i| one(i * (rope::AXIS - 1) / 8)).collect()
        };
        let rows: Vec<Vec<f64>> = (0..34).map(|m| at(12.0 + f64::from(m))).collect();
        for i in 0..rows[0].len() {
            points += 1;
            let before = turns;
            let (mut far, mut way) = (rows[0][i], 0.0f64);
            for row in &rows {
                // A turn is one that goes back by a hundredth of its height.
                let by = row[i] - far;
                if by * way > 0.0 || (way == 0.0 && by.abs() > 0.01) {
                    (far, way) = (row[i], by.signum());
                } else if by.abs() > 0.01 {
                    turns += 1;
                    (far, way) = (row[i], by.signum());
                }
            }
            wave += (turns > before + 1) as i32;
        }
    }
    // Once is how a bend straightens. More than once is waving.
    eprintln!("{turns} turns of {points} points in 34 minutes, {wave} turn more than once");
    assert_eq!(wave, 0);
}

/// Jets of the calm Sun come up everywhere, as many and as long as measured, and the same ones
/// at the same minute. None is there or gone at once.
#[test]
fn jets_come_and_go() {
    let star = Star::sun();
    let at = |m: f64| grass::jets(&star, m);
    let (mut many, mut tall, mut minutes) = (0, 0.0, 0);
    for k in 0..3000 {
        for j in at(f64::from(k) + 0.5) {
            many += 1;
            tall += j.tall;
            assert!((14.0..=50.0).contains(&j.tall) && (0.0..1.0).contains(&j.over));
            assert!((j.at.length() - 1.0).abs() < 1e-9);
        }
        minutes += 1;
    }
    // An hour has 60 of them, 16 minutes each: 16 at a time.
    let (at_once, tall) = (f64::from(many) / f64::from(minutes), tall / f64::from(many));
    eprintln!("{at_once:.1} jets at a time, {tall:.0} Mm high on average");
    assert!((14.5..17.5).contains(&at_once) && (22.0..30.0).contains(&tall));
    let (a, b) = (at(777.0), at(777.02));
    for j in &a {
        // Whoever is not there any more had sunk to nothing, and nobody jumps.
        match b.iter().find(|i| i.own == j.own) {
            Some(i) => assert!(i.over > j.over && i.over - j.over < 0.01 && i.at == j.at),
            None => assert!(j.over > 0.99),
        }
    }
    let again: Vec<i32> = at(777.0).iter().map(|j| j.own).collect();
    assert_eq!(again, a.iter().map(|j| j.own).collect::<Vec<_>>());
}

/// Threads of a loop come, stay and go: one is dark whenever it takes another place, it gets
/// brighter over minutes, and those of a bundle do not do it all at once.
#[test]
fn threads_come_and_go() {
    let of = |t: f32, k: i32| shape::turn(t, shape::hash(k / 40, 1, 9), shape::hash(k, 2, 9));
    let (mut sum, mut quick, mut most) = (0.0, 0.0f32, 0.0f32);
    for k in 0..400 {
        let mut last = of(5000.0, k);
        for m in 1..7200 {
            let now = of(5000.0 + m as f32 / 6.0, k);
            if now.aside != last.aside || now.up != last.up {
                assert!(now.lit + last.lit < 0.06 && now.there + last.there < 0.06);
            }
            // In a tenth of a minute, over how bright it can be.
            quick = quick.max((now.lit - last.lit).abs());
            most = most.max(now.lit);
            sum += now.lit / (400.0 * 7199.0);
            last = now;
        }
    }
    eprintln!("on average {sum:.2} bright, {most:.1} at most, {quick:.2} more in ten seconds");
    assert!((0.85..1.15).contains(&sum) && quick < 0.05 * most);
    let mut lights: f32 = 0.0;
    for t in 0..2000 {
        let now = (0..40).filter(|k| (0.0..0.4).contains(&of(t as f32 * 3.0, *k).there));
        lights = lights.max(now.count() as f32 / 40.0);
    }
    eprintln!("at most {lights:.2} of a bundle are about to change their place");
    assert!(lights < 0.6, "{lights}");
    // The minutes of the card begin anew.
    for k in 0..400 {
        let (a, b) = (of(AGE as f32, k), of(0.0, k));
        assert!((a.lit - b.lit).abs() < 0.03 && (a.aside == b.aside || a.lit < 0.03));
    }
}
