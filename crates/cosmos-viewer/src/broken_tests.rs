//! Pictures of two moons that break, from moments that `cosmos-crash`'s example `torn` has
//! kept (research/notes/ring-moons-break.md).

use super::open_tests::{Easel, SIZE};
use super::*;
use cosmos_crash::course::{Maker, News};
use cosmos_crash::torn::{Meeting, Still, Units};
use glam::DVec3;

/// As in `cosmos-crash/examples/torn.rs`.
fn meeting(angle: f64, kms: Option<f64>) -> Meeting {
    let mut v = [
        DVec3::new(0.022_298_5, 1.165_259_9, 0.0),
        DVec3::new(0.412_949_8, 1.103_793_8, 0.0),
    ];
    let at = DVec3::new(0.696_283, -0.255_727, 0.0);
    if let Some(speed) = kms {
        let by = v[1] - v[0];
        let change = by * 0.5 * (speed / cosmos_crash::torn::ring_kms() / by.length() - 1.0);
        v = [v[0] - change, v[1] + change];
    }
    let by = v[1] - v[0];
    let way = glam::DQuat::from_rotation_z(angle.to_radians()) * -by.normalize();
    let x = way * 0.044 - by * (0.3 * 0.044 / by.length());
    Meeting {
        gm: [1e-5; 2],
        wide: [0.022; 2],
        r: [at - x * 0.5, at + x * 0.5],
        v,
    }
}

fn read(path: &str) -> Vec<Still> {
    let all: Vec<f32> = bytemuck::pod_collect_to_vec(&std::fs::read(path).expect(path));
    let mut stills = vec![];
    let mut at = 0;
    while at < all.len() {
        let n = all[at + 1] as usize;
        let own = all[at + 2..at + 2 + 7 * n].as_chunks::<7>().0;
        stills.push(Still {
            time: f64::from(all[at]),
            x: own.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect(),
            v: own.iter().map(|p| Vec3::new(p[3], p[4], p[5])).collect(),
            heat: own.iter().map(|p| p[6]).collect(),
        });
        at += 2 + 7 * n;
    }
    stills
}

/// COSMOS_BREAK="DIR ANGLE OUT DISTANCE UNTIL TIME[,TIME..]": from DIR/ANGLE.bin, seen from
/// DISTANCE away; the run ends UNTIL after the touch, and pictures are taken at TIME after it.
/// ANGLE can include @KMS as in torn. Append yaw, pitch and sun turn in radians, space separated.
#[test]
#[ignore = "makes pictures"]
fn pictures_of_a_break() {
    let Ok(all) = std::env::var("COSMOS_BREAK") else {
        return;
    };
    let args: Vec<&str> = all.split(' ').collect();
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let number = |k: usize| args[k].parse::<f64>().expect("a number");
    let (angle, speed) = args[1].split_once('@').map_or((args[1], None), |(a, v)| {
        (a, Some(v.parse().expect("speed in km/s")))
    });
    let m = meeting(angle.parse().expect("angle"), speed);
    let view = |i, default| {
        args.get(i)
            .map_or(default, |s: &&str| s.parse::<f32>().expect("radians"))
    };
    let touch = m.before();
    let mut stills = read(&format!("{}/{}.bin", args[0], args[1])).into_iter();
    // As `torn` says it.
    let units = Units::new(0.127_136_986_6);
    let own = |k: usize, at: DVec3| thrown::Own {
        id: k as u32,
        at,
        radius: 0.022,
        face: 0.022,
    };
    let were = [0, 1].map(|k| own(k, m.r[k]));
    let mut easel = Easel::new(ctx, Vec3::new(0.0, -2.0, 1.0));
    easel.renderer.turn = view(8, 0.0);
    let axes = easel.renderer.around_moons().things(&were, &[], None);
    let turned = [0, 1].map(|k| broken_moons::turned(axes[k].face.expect("a face").axes));
    let first = stills.next().expect("a start");
    let (mut maker, mut course) = Maker::new(m, units, &first, turned, 7);
    let until = touch + number(4);
    let began = std::time::Instant::now();
    for s in std::iter::once(first).chain(stills.take_while(|s| s.time <= until)) {
        maker.push(s).into_iter().for_each(|n| course.take(n));
    }
    let each = began.elapsed().as_secs_f64() * 1e3 / course.moments.len() as f64;
    let rest = maker.end(course.moments.last().expect("a moment"));
    course.take(News::Rest(rest));
    for k in &course.rest.as_ref().expect("the end").moons {
        println!("left: {:.3} at {:.3}, spin {:.2}", k.share, k.x, k.spin);
    }
    println!("a moment takes {each:.1} ms");
    let mesh = broken_moons::Mesh::new(&ctx.device, &course);
    // The maps take a while.
    let mut size_of = 0;
    for (k, time) in args[5].split(',').enumerate() {
        let time = touch + time.parse::<f64>().expect("a time");
        let middle = course.middle(time).0.as_vec3();
        let mut cam = crate::camera::Camera::new();
        (cam.now.target, cam.now.distance) = (middle, number(3) as f32);
        (cam.now.yaw, cam.now.pitch) = (view(6, -1.1), view(7, 0.42));
        let mut frame = super::tests::seen_from(&cam, SIZE);
        (frame.intensity, frame.exposure) = (0.018, 1.3);
        easel.frame = frame;
        let mut picture = vec![];
        for _ in 0..if k == 0 { 40 } else { 1 } {
            let breaks = Breaks {
                id: 1,
                course: &course,
                mesh: &mesh,
                time,
                left: [broken_moons::Where::Flies; 2],
                fades: 0.0,
                were,
            };
            let began = std::time::Instant::now();
            (easel.renderer).set_broken((&ctx.device, &ctx.queue), Some(breaks));
            size_of = began.elapsed().as_micros();
            // As in the game, upload the surviving moons after set_broken. Otherwise
            // the ring sees only Saturn and draws straight through both moons.
            let planet = ([0.0; 3], crate::PLANET_DISC, [0.5; 3]);
            easel.renderer.set_discs(&ctx.queue, &[planet]);
            easel.renderer.set_flows(&ctx.queue, &[], time);
            let n = if k == 0 && picture.is_empty() {
                0
            } else {
                3_000_000
            };
            picture = easel.colours(Some(n), |_| false);
        }
        let out = format!("{}-{k}.png", args[2]);
        let file = std::fs::File::create(&out).expect("OUT");
        let mut png = png::Encoder::new(file, SIZE.0, SIZE.1);
        png.set_color(png::ColorType::Rgb);
        let words: Vec<u8> = picture.iter().flatten().map(|x| *x as u8).collect();
        let mut to = png.write_header().expect("OUT");
        to.write_image_data(&words).expect("OUT");
    }
    println!("a picture's shards take {size_of} us to place");
}

/// The shards take over from the whole moons in one picture. No edge moves by more than a pixel
/// and a half and the light stays the same to a tenth (bound B7).
#[test]
fn nobody_sees_the_shards_take_over() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let m = meeting(40.0, None);
    let (middle, drift) = m.middle();
    // As they come out of their rest: pieces evenly in two balls.
    let mut still = Still::default();
    for k in 0..2 {
        let n = 4_000;
        for i in 0..n {
            let part = (f64::from(i) + 0.5) / f64::from(n);
            let z = 1.0 - 2.0 * (part * 611.0).fract();
            let (s, c) = (f64::from(i) * 2.399_963).sin_cos();
            let r = (1.0 - z * z).sqrt();
            let off = DVec3::new(r * c, r * s, z) * part.cbrt() * m.wide[k];
            still.x.push((m.r[k] - middle + off).as_vec3());
            still.v.push((m.v[k] - drift).as_vec3());
            still.heat.push(0.0);
        }
    }
    let mut next = still.clone();
    next.time = 0.5 * m.before();
    let dt = next.time as f32;
    (next.x.iter_mut().zip(&next.v)).for_each(|(x, v)| *x += *v * dt);
    let mut easel = Easel::new(ctx, Vec3::new(0.0, -2.0, 1.0));
    let own = [0, 1].map(|k| thrown::Own {
        id: k as u32,
        at: m.r[k],
        radius: m.wide[k],
        face: m.wide[k],
    });
    let axes = easel.renderer.around_moons().things(&own, &[], None);
    let turned = [0, 1].map(|k| broken_moons::turned(axes[k].face.expect("a face").axes));
    let (mut maker, mut course) = Maker::new(m, Units::new(0.127), &still, turned, 7);
    for s in [still, next] {
        maker.push(s).into_iter().for_each(|n| course.take(n));
    }
    // The ring makes room for them, and is stirred, where they are drawn and by how they move.
    let shown = broken_moons::Shown::of(&course, 0.0, [broken_moons::Where::Flies; 2], 0.0);
    let shown = shown.expect("they are there");
    for k in 0..2 {
        let ((at, wide), [x, y, there]) = (shown.whole[k], shown.flows[k]);
        let off = at.distance(m.r[k].as_vec3()) / wide;
        let slip = (m.v[k].truncate().as_vec2() - glam::vec2(x, y)).length();
        println!(
            "the ring has moon {k} {off:.4} radii off and {slip:.4} too fast, {there:.3} of it"
        );
        assert!(
            off < 0.01 && slip < 0.01 && there > 0.99,
            "{off} {slip} {there}"
        );
        assert!((f64::from(wide) / m.wide[k] - 1.0).abs() < 0.01);
    }
    let mesh = broken_moons::Mesh::new(&ctx.device, &course);
    let mut cam = crate::camera::Camera::new();
    // Larger on the picture than in the opening.
    (cam.now.target, cam.now.distance) = (middle.as_vec3(), 0.34);
    (cam.now.yaw, cam.now.pitch) = (-1.1, 0.42);
    let mut frame = super::tests::seen_from(&cam, SIZE);
    (frame.intensity, frame.exposure) = (0.018, 1.3);
    easel.frame = frame;
    let card = (&ctx.device, &ctx.queue);
    let planet = ([0.0; 3], crate::PLANET_DISC, [0.5; 3]);
    let mut draw = |what: u32, ring: u32| {
        easel.renderer.set_broken(card, None);
        easel.renderer.set_discs(&ctx.queue, &[planet]);
        if what == 1 {
            let disc = |o: &thrown::Own| (o.at.as_vec3().to_array(), o.radius as f32, [0.78; 3]);
            let all = [planet, disc(&own[0]), disc(&own[1])];
            easel.renderer.set_discs(&ctx.queue, &all);
            easel.renderer.set_moons(&own, &[]);
        } else if what == 2 {
            let breaks = Breaks {
                id: 1,
                course: &course,
                mesh: &mesh,
                time: 0.0,
                left: [broken_moons::Where::Flies; 2],
                fades: 0.0,
                were: own,
            };
            easel.renderer.set_broken(card, Some(breaks));
            easel.renderer.set_discs(&ctx.queue, &[planet]);
        }
        easel.colours(Some(ring), |_| false)
    };
    // Their maps take a while.
    (0..40).for_each(|_| drop(draw(1, 0)));
    let [empty, whole, shards] = [0, 1, 2].map(|what| draw(what, 0));
    let [bare, shade, after] = [0, 1, 2].map(|what| draw(what, 3_000_000));
    let light = |p: &[f32; 3]| (p[0] + p[1] + p[2]) / 3.0;
    let mask = |a: &[[f32; 3]]| -> Vec<bool> {
        let all = a.iter().zip(&empty);
        all.map(|(a, b)| light(a) - light(b) > 12.0).collect()
    };
    let (a, b) = (mask(&whole), mask(&shards));
    let (wide, high) = (SIZE.0 as i32, SIZE.1 as i32);
    let near = |m: &[bool], x: i32, y: i32, is: bool| {
        (-1..=1)
            .flat_map(|i| (-1..=1).map(move |j| (x + i, y + j)))
            .any(|(x, y)| {
                let inside = (0..wide).contains(&x) && (0..high).contains(&y);
                inside && m[(y * wide + x) as usize] == is
            })
    };
    // Their shadows on the ring stay as dark as they were: none is thrown twice.
    let sun = SUN.normalize();
    let (mut ring, mut dark) = (0.0, [0.0; 2]);
    let mut many = 0;
    for m in &own {
        for i in 0..40 {
            let p = m.at.as_vec3()
                - sun.with_z(0.0).normalize() * m.radius as f32 * (1.2 + 0.05 * i as f32);
            let c = frame.view_proj * p.extend(1.0);
            let x = ((0.5 + 0.5 * c.x / c.w) * wide as f32) as i32;
            let y = ((0.5 - 0.5 * c.y / c.w) * high as f32) as i32;
            if (2..wide - 2).contains(&x) && (2..high - 2).contains(&y) && !near(&a, x, y, true) {
                let k = (y * wide + x) as usize;
                ring += light(&bare[k]);
                dark = [dark[0] + light(&shade[k]), dark[1] + light(&after[k])];
                many += 1;
            }
        }
    }
    println!("{many} places in the shadow: {ring:.0} without, {dark:.0?} with moons and shards");
    assert!(many > 15 && dark[0] < 0.6 * ring, "the test sees no shadow");
    assert!((0.8..1.25).contains(&(dark[1] / dark[0])), "{dark:?}");
    let mut off = 0;
    for y in 0..high {
        for x in 0..wide {
            let k = (y * wide + x) as usize;
            off += u32::from(a[k] != b[k] && !near(&a, x, y, b[k]));
        }
    }
    let sum = |p: &[[f32; 3]]| -> [f32; 3] {
        let both = p.iter().zip(a.iter().zip(&b)).filter(|(_, m)| *m.0 && *m.1);
        both.fold([0.0; 3], |s, (p, _)| std::array::from_fn(|k| s[k] + p[k]))
    };
    let (before, after) = (sum(&whole), sum(&shards));
    let ratio: [f32; 3] = std::array::from_fn(|k| after[k] / before[k]);
    let size = a.iter().filter(|m| **m).count();
    // Well inside of a moon none is as dark as the night behind it.
    let holes = (0..a.len()).filter(|&k| {
        let (x, y) = ((k as i32) % wide, (k as i32) / wide);
        let night = light(&shards[k]) < light(&empty[k]) + 4.0;
        a[k] && !near(&a, x, y, false) && night
    });
    let holes = holes.count();
    println!("{size} pixels of moon, {off} of another edge, {holes} holes, light {ratio:.3?}");
    assert_eq!(holes, 0, "the night shines through between the shards");
    assert!(size > 5_000);
    assert!(off <= size as u32 / 1000, "{off} pixels of {size}");
    assert!(ratio.iter().all(|r| (0.9..1.1).contains(r)), "{ratio:?}");
}
