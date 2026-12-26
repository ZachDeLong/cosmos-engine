//! Saturn's light and clouds against what Cassini saw (ADR-064,
//! research/notes/saturn-planet.md).

use super::*;

/// Angles between Sun and eye in Cassini's pictures, and for red, green and blue
/// Barkstrom's exponent in them and the logarithm of the brightness that ground with
/// Sun and eye overhead would have, against that at 16 degrees.
const SEEN: [(f64, [f64; 3], [f64; 3]); 6] = [
    (16.0, [1.606, 1.559, 1.379], [0.0, 0.0, 0.0]),
    (64.0, [1.441, 1.385, 1.232], [-0.185, -0.230, -0.221]),
    (99.6, [1.352, 1.320, 1.197], [-0.287, -0.273, -0.246]),
    (120.1, [1.286, 1.233, 1.140], [-0.281, -0.256, -0.191]),
    (134.0, [1.212, 1.172, 1.066], [-0.219, -0.183, -0.097]),
    (141.9, [1.196, 1.122, 1.045], [-0.150, -0.092, 0.000]),
];

/// Saturn on [`DAY`] without its ring's shadow and light, from `side` degrees beside
/// the Sun: the picture, and what is needed to find a place in it.
struct Bare {
    t: Thing,
    view: View,
    sun: DVec3,
    picture: Vec<[f32; 4]>,
}

impl Bare {
    fn new(easel: &mut Easel, side: f64, far: f64) -> Self {
        let t = thing(World::Saturn, DAY);
        let sun = -t.r.normalize();
        let east = t.face.unwrap().axes[2].cross(sun).normalize();
        let (s, c) = side.to_radians().sin_cos();
        // From so far that all of it is seen under one angle, as large as from `far`.
        let mut view = camera(&t, sun * c + east * s, 60.0);
        view.tan = view.tan.map(|x| x * far / 60.0);
        easel.ready(&view, &[t], false);
        let globe = ball(&view, &t, sun).and_then(|b| b.globe());
        let globe = globe.map(|(w, mut g)| {
            // `Globe::ring.z`: there is one.
            g[50] = 0.0;
            // `Globe::sun.w`: towards the night side a picture is exposed longer.
            g[23] = 1.75;
            (w, g)
        });
        let enc = easel.encode(&view, &[globe], None, None);
        let picture = easel.read(enc);
        Self {
            t,
            view,
            sun,
            picture,
        }
    }

    /// The cosines to the eye and to the Sun, and the light, between four pixels.
    fn at(&self, lat: f64, lon: f64) -> Option<(f64, f64, [f64; 3])> {
        let (p, up) = ground(&self.t, lat, lon);
        let mu = up.dot((self.view.eye - p).normalize());
        if mu < 0.05 {
            return None;
        }
        let [x, y, _] = self.view.place(p)?;
        let (x, y) = (x - 0.5, y - 0.5);
        let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
        if x < 0.0 || y < 0.0 || x as usize + 1 >= w || y as usize + 1 >= h {
            return None;
        }
        let k = y as usize * w + x as usize;
        let (fx, fy) = (x.fract(), y.fract());
        let light = std::array::from_fn(|c| {
            let g = |k: usize| self.picture[k][c] as f64;
            let up = g(k) * (1.0 - fx) + g(k + 1) * fx;
            up * (1.0 - fy) + (g(k + w) * (1.0 - fx) + g(k + w + 1) * fx) * fy
        });
        Some((mu, up.dot(self.sun), light))
    }
}

/// How bright each place of a latitude is follows Cassini's pictures from the middle
/// to near the edge and near the night, and from one side of the Sun to the other:
/// one number for each colour does for all of them.
#[test]
fn its_light_falls_off_as_cassini_saw_it() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let mut all: [Vec<f64>; 3] = Default::default();
    for (side, by, bright) in SEEN {
        let bare = Bare::new(&mut easel, side, 9.0);
        let mut here: [Vec<f64>; 3] = Default::default();
        for lon in 0..360 {
            let Some((mu, mu0, light)) = bare.at(-26.0, lon as f64) else {
                continue;
            };
            if mu < 0.16 || mu0 < 0.16 {
                continue;
            }
            for c in 0..3 {
                let should = (2.0 * mu * mu0 / (mu + mu0)).powf(by[c]) / mu * bright[c].exp();
                here[c].push((light[c] / should).ln());
            }
        }
        assert!(here[0].len() > 8, "{side}: {} places", here[0].len());
        let spread = here.each_ref().map(|v| {
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            v.iter().map(|x| (x - mean).abs()).fold(0.0, f64::max)
        });
        println!("{side}: {} places, off by {spread:.3?}", here[0].len());
        assert!(spread.iter().all(|s| *s < 0.08), "{side}: {spread:?}");
        for (all, here) in all.iter_mut().zip(here) {
            all.push(here.iter().sum::<f64>() / here.len() as f64);
        }
    }
    for (c, v) in all.iter().enumerate() {
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let off = v.iter().map(|x| (x - mean).abs()).fold(0.0, f64::max);
        assert!(off < 0.05, "colour {c}: {v:?}");
    }
}

/// Day goes over into night softly: a few hundredths of the light are left where the
/// Sun sets, as Cassini saw, nothing is ten degrees on, and no step is in between.
#[test]
fn its_dusk_is_soft() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let bare = Bare::new(&mut easel, 90.0, 2.2);
    let row = |k: usize| bare.at(-10.0, k as f64 * 0.25);
    let row: Vec<_> = (0..1440).filter_map(row).filter(|p| p.0 > 0.3).collect();
    let day = row.iter().map(|p| p.2[0]).fold(0.0, f64::max);
    let near = |mu0: f64| {
        let off = |p: &&(f64, f64, [f64; 3])| (p.1 - mu0).abs();
        let p = row.iter().min_by(|a, b| off(a).total_cmp(&off(b))).unwrap();
        assert!((p.1 - mu0).abs() < 0.01, "{mu0} is not in sight");
        p.2[0] / day
    };
    let (sets, night) = (near(0.0), near(-0.18));
    println!("{sets:.4} of the light where the Sun sets, {night:.5} beyond");
    assert!((0.01..0.06).contains(&sets), "{sets}");
    assert!(night < 0.002, "{night}");
    let jump = row.windows(2).map(|w| (w[0].2[0] - w[1].2[0]).abs() / day);
    let jump = jump.fold(0.0, f64::max);
    assert!(jump < 0.03, "a step of {jump}");
}

/// The haze ends softly over the clouds, within some 300 km.
#[test]
fn its_edge_is_hazy() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    // Close over the clouds, where a pixel is some kilometres, along the horizon.
    const KM: f64 = 2500.0;
    let t = thing(World::Saturn, DAY);
    let sun = -t.r.normalize();
    let high = |lon: &i32| (ground(&t, -30.0, *lon as f64).1.dot(sun) * 1e6) as i64;
    let noon = (0..360).max_by_key(high).unwrap();
    let (p, up) = ground(&t, -30.0, noon as f64);
    let eye = p + up * (KM / UNIT_KM);
    let mut f = Flight::new();
    // The horizon is some sixteen degrees down.
    let ahead = up.any_orthonormal_vector();
    f.look_from(eye, eye + ahead - up * 0.29, [0.0; 2]);
    let view = f.view(SIZE);
    easel.ready(&view, &[t], false);
    let picture = easel.draw(&view, &[t]);
    // Down through the horizon: dark, then light within the haze's height. The
    // camera's own up is not the ground's.
    let down = [-up.dot(view.right), up.dot(view.up)];
    let long = down[0].hypot(down[1]);
    let at = |k: i32| {
        let of = |size: u32, down: f64| size as f64 * 0.5 + down / long * k as f64;
        let (x, y) = (of(SIZE.0, down[0]), of(SIZE.1, down[1]));
        picture[y as usize * SIZE.0 as usize + x as usize][1]
    };
    let line: Vec<f32> = (-250..250).map(at).collect();
    let most = line.iter().copied().fold(0.0, f32::max);
    let first = line.iter().position(|v| *v > 0.02 * most).unwrap();
    let full = line.iter().position(|v| *v > 0.7 * most).unwrap();
    assert!(first > 10 && full < 490, "no horizon: {first} {full}");
    let far = (2.0 * 59_000.0 * KM + KM * KM).sqrt();
    let pixel = far * 2.0 * view.tan[1] / SIZE.1 as f64;
    let km = (full - first) as f64 * pixel;
    println!("{} pixels of about {pixel:.1} km", full - first);
    assert!((40.0..500.0).contains(&km), "{km} km");
}

/// The clouds of the sharp map are where Cassini saw them, not mirrored, turned or
/// upside down, and as strong as there: the great storm of 2008 at 40° south, the
/// calm beside it, and the dark eyes of both poles.
#[test]
fn its_clouds_are_where_they_should_be() {
    let map = folder().and_then(|f| read(&f, World::Saturn).ok());
    let Some(map) = map.filter(|m| m.layer(Kind::Slopes).is_some()) else {
        eprintln!("SKIP: no map of Saturn with clouds");
        return;
    };
    let chart = Chart::from(&map);
    let red = |p, wide: f64| {
        let v = chart.mean(Kind::Slopes, p, wide)[0];
        (v * 255.0 - 128.0) / 127.0 * chart.1
    };
    let storm = red((-40.0, 67.3), 0.8);
    println!("the storm is {storm:.3} brighter, as a logarithm");
    assert!(storm > 0.08, "{storm}");
    for (what, p) in [
        ("east of it", (-40.0, 90.0)),
        ("mirrored", (-40.0, -67.3)),
        ("in the north", (40.0, 67.3)),
    ] {
        assert!(red(p, 0.8).abs() < 0.04, "{what}: {}", red(p, 0.8));
    }
    for lat in [89.8, -89.8] {
        let (eye, round) = (red((lat, 0.0), 0.3), red((lat, 0.0), 6.0));
        assert!(eye < round - 0.03, "{lat}: {eye} in {round}");
    }
    // No more than a few parts in a hundred anywhere else: Saturn is calm.
    for lat in [-60, -45, -20, 0, 20, 35, 50, 65] {
        let v = chart.at(
            Kind::Slopes,
            &(0..3600)
                .map(|k| (lat as f64, k as f64 * 0.1))
                .collect::<Vec<_>>(),
        );
        let v = v.iter().map(|v| (v[0] * 255.0 - 128.0) / 127.0 * chart.1);
        let v: Vec<f64> = v.collect();
        let mean = v.iter().sum::<f64>() / 3600.0;
        let rms = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 3600.0).sqrt();
        println!("{lat}: {:.2}%", rms * 100.0);
        assert!((0.001..0.04).contains(&rms), "{lat}: {rms}");
        // And no seam where the longitudes begin.
        assert!((v[0] - v[3599]).abs() < 0.04, "{lat}: a seam");
    }
}

/// The clouds do not pop in when their map arrives: from one frame to the next the
/// storm of 2008 grows by a small part of what it is in the end.
#[test]
fn its_clouds_fade_in() {
    let map = folder().and_then(|f| read(&f, World::Saturn).ok());
    if map.is_none_or(|m| m.layer(Kind::Slopes).is_none()) {
        eprintln!("SKIP: no map of Saturn with clouds");
        return;
    }
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    easel.planets.look_in(folder());
    // An hour when the storm has noon.
    let up = |t: &Thing| ground(t, -40.0, 67.3).1;
    let t = (0..48)
        .map(|h| thing(World::Saturn, DAY + h as f64 / 96.0))
        .max_by(|a, b| {
            let light = |t: &Thing| up(t).dot(-t.r.normalize());
            light(a).total_cmp(&light(b))
        })
        .unwrap();
    let view = camera(&t, up(&t), 3.0);
    let at = |lon: f64| view.place(ground(&t, -40.0, lon).0).unwrap();
    let (storm, beside) = (at(67.3), at(90.0));
    let mut all = vec![];
    let begun = Instant::now();
    while easel.planets.bodies[Body::from(World::Saturn).number()].shows < 1.0 || all.len() < 2 {
        let picture = easel.draw(&view, &[t]);
        let light = |p: [f64; 3]| -> f64 {
            let one = |k: i32| {
                let (x, y) = (p[0] as i32 + k % 5 - 2, p[1] as i32 + k / 5 - 2);
                picture[y as usize * SIZE.0 as usize + x as usize][0] as f64
            };
            (0..25).map(one).sum::<f64>() / 25.0
        };
        // Nothing is drawn before the small map is there.
        if light(beside) > 0.0 {
            all.push(light(storm) / light(beside));
        }
        assert!(begun.elapsed().as_secs() < 60, "no map");
    }
    let (first, last) = (all[0], *all.last().unwrap());
    let step = all.windows(2).map(|w| (w[1] - w[0]).abs());
    let step = step.fold(0.0, f64::max);
    println!("the storm: from {first:.3} to {last:.3}, at most {step:.4} in a frame");
    assert!(last - first > 0.1, "from {first} to {last}");
    assert!(step < 0.1 * (last - first), "{step} in a frame");
}

/// What Saturn costs at 2560 x 1440 when it fills the picture, from afar to close
/// over its clouds.
#[test]
#[ignore = "a measurement"]
fn frame_times_of_saturn() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    const WIDE: (u32, u32) = (2560, 1440);
    let mut easel = Easel::sized(ctx, WIDE);
    let maps = folder();
    easel.planets.look_in(maps.clone());
    println!("{}", ctx.adapter_summary());
    let t = thing(World::Saturn, DAY);
    let sun = -t.r.normalize();
    let from = (sun + t.face.unwrap().axes[2] * 0.3).normalize();
    for (what, km) in [
        ("30,000 km over it", 30_000.0),
        ("9,000 km", 9_000.0),
        ("2,500 km", 2_500.0),
        ("500 km", 500.0),
    ] {
        let mut f = Flight::new();
        let ground = 60_000.0 / UNIT_KM;
        f.look_from(t.r + from * (ground + km / UNIT_KM), t.r, [0.0; 2]);
        let view = f.view(WIDE);
        let begun = Instant::now();
        let body = Body::from(World::Saturn).number();
        while maps.is_some() && easel.planets.bodies[body].shows < 1.0 {
            easel.time(&view, &[t]);
            assert!(begun.elapsed().as_secs() < 60, "no map");
        }
        let nothing: Vec<Thing> = vec![];
        let mut median = |things: &[Thing]| {
            let mut all: Vec<f64> = (0..120).map(|_| easel.time(&view, things)).collect();
            all.sort_by(f64::total_cmp);
            all[60]
        };
        let (with, without) = (median(&[t]), median(&nothing));
        println!("  {what:<18} {with:.3} ms, {without:.3} without it");
    }
}
