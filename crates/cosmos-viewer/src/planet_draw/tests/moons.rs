//! What the card makes of a moon: its numbers, its mountains and their shadows, and the
//! place where something fell on it.

use super::*;
use crate::render::planet_draw::airless::{Around, Home, Hoop, Scar, ground, locked};
use crate::render::planet_map::{FINER, MOONS};

/// A moon of a planet that is a million kilometres away, with a ring about it.
fn moon(name: &str, scar: Option<Scar>) -> Thing {
    let r = DVec3::new(8.0, 3.0, 0.4);
    let body = Body::named(name).unwrap();
    let from = DVec3::new(-0.6, 0.8, 0.02) * (3e5 / UNIT_KM);
    let up = DVec3::new(0.1, 0.4, 0.9).normalize();
    let around = Around {
        home: Some(Home {
            r: r - from,
            radius: 6e4 / UNIT_KM,
            tint: [0.6, 0.5, 0.4],
            ring: Some(Hoop {
                up,
                from: 7e4 / UNIT_KM,
                to: 1.4e5 / UNIT_KM,
                shade: 0.6,
                lends: 0.62,
            }),
        }),
        scar,
        dim: 0.0,
        line: 0.0,
        other: None,
    };
    Thing {
        who: Who::Moon(0),
        r,
        radius: 500.0 / UNIT_KM,
        gm: 1e-12,
        star: false,
        color: [0.5; 3],
        face: Some(Face::moon(body, locked(from, up), 0.0, around)),
        name: "a moon",
    }
}

/// All that have maps in the program.
fn all() -> Vec<&'static str> {
    let maps = planet_map::split(SMALL_MOONS).unwrap();
    maps.iter().map(|m| m.body.name()).collect()
}

#[test]
fn a_moons_every_pixel_is_a_number() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    assert!(all().len() >= 10);
    for name in all().into_iter().chain(["Moon", "Mercury"]) {
        let scar = Scar {
            to: DVec3::new(0.3, 0.2, 0.9),
            radius: 0.2,
            hot: 1.0,
            there: 1.0,
        };
        let t = moon(name, Some(scar));
        let reach = ground(t.face.unwrap().body()).map_or(1.3, |g| g.reach);
        let [x, y, z] = t.face.unwrap().axes;
        let sun = -t.r.normalize();
        easel.ready(&camera(&t, sun, 5.0), &[t], false);
        for from in [x, y, z, -z, sun, -sun, sun + z * 1e-4, z + x * 1e-5] {
            for far in [0.5, 1.0, reach + 0.012, 1.5, 4.0, 900.0, 1e6] {
                for past in [0.0, 0.6, 1.3] {
                    let mut f = Flight::new();
                    let eye = t.r + from.normalize() * (far * t.radius);
                    f.look_from(eye, t.r, [past, 0.2]);
                    let picture = easel.draw(&f.view(SIZE), &[t]);
                    let good = |c: &[f32; 4]| c.iter().all(|x| x.is_finite() && *x >= 0.0);
                    let bad = picture.iter().position(|c| !good(c));
                    let bad = bad.map(|k| (k, picture[k]));
                    assert!(
                        bad.is_none(),
                        "{name} from {from} at {far}, {past}: {bad:?}"
                    );
                }
            }
        }
    }
}

/// Day is where the Sun is, on each of them and from every side.
#[test]
fn a_moons_day_faces_the_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    for name in all() {
        let t = moon(name, None);
        let sun = -t.r.normalize();
        let side = sun.any_orthonormal_vector();
        for turn in 0..6 {
            let (s, c) = (turn as f64).sin_cos();
            let from = side * c + sun.cross(side) * s;
            let view = camera(&t, from, 5.0);
            easel.ready(&view, &[t], false);
            let picture = easel.draw(&view, &[t]);
            let mut light = [0.0f64; 2];
            for (i, c) in picture.iter().enumerate() {
                let x = (i % SIZE.0 as usize) as f64 + 0.5 - SIZE.0 as f64 * 0.5;
                let y = (i / SIZE.0 as usize) as f64 + 0.5 - SIZE.1 as f64 * 0.5;
                let day = x * sun.dot(view.right) - y * sun.dot(view.up) > 0.0;
                light[day as usize] += (c[0] + c[1] + c[2]) as f64;
            }
            // Iapetus has one side as dark as coal.
            // Vesta is no ball: the line between day and night leans on it by up to 13
            // degrees, and some of the day is on the night's side of the middle.
            let most = match name {
                "Iapetus" => 3.0,
                "Vesta" => 6.0,
                _ => 8.0,
            };
            assert!(light[1] > most * light[0], "{name}, {turn}: {light:?}");
        }
    }
}

/// Where the Sun was put away nothing lights a moon, and every pixel is still a number.
#[test]
fn without_a_sun_a_moon_is_dark() {
    for name in ["Moon", "Mercury", "Rhea"] {
        let t = moon(name, None);
        let view = camera(&t, DVec3::X, 4.0);
        let words = |sun| ball(&view, &t, sun).unwrap().globe().unwrap().1;
        let (dark, lit) = (words(DVec3::ZERO), words(-t.r));
        assert!(dark.iter().all(|x| x.is_finite()), "{name}: {dark:?}");
        // The place of its light: nothing there, whatever its way.
        let bright = 5 * 4 + 3;
        assert!(dark[bright] == 0.0 && lit[bright] > 1.0, "{name}");
    }
}

/// A folder with a map of Rhea: grey, and flat but for a round hill of three degrees at
/// latitude 0, longitude 90 that is 0.06 radii high.
fn one_hill() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cosmos-hill-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let size = 512u32;
    let (range, high) = (0.08, 0.06);
    let jpeg = |data: &[u8], tall: u32, kind| {
        let mut out = vec![];
        let e = jpeg_encoder::Encoder::new(&mut out, 97);
        e.encode(data, size as u16, tall as u16, kind).unwrap();
        out
    };
    let heights = std::array::from_fn(|face| {
        let at = |k: u32| {
            let [x, y, z] = way(face, (k % size) as f64 + 0.5, (k / size) as f64 + 0.5, size);
            let d = DVec3::new(x, y, z).normalize();
            let off = d.angle_between(DVec3::Y).to_degrees();
            let h = high * (1.0 - ((off - 2.0) / 1.0).clamp(0.0, 1.0));
            (h / range * 127.0) as f32
        };
        let all: Vec<f32> = (0..size * size).map(at).collect();
        let mut data: Vec<u8> = all.iter().map(|h| (h.round() + 128.0) as u8).collect();
        let rest = all
            .iter()
            .map(|h| ((h - h.round()) * FINER + 128.0).round() as u8);
        data.extend(rest);
        jpeg(&data, 2 * size, jpeg_encoder::ColorType::Luma)
    });
    let grey = vec![140u8; (size * size * 3) as usize];
    let grey = jpeg(&grey, size, jpeg_encoder::ColorType::Rgb);
    let body = Body::named("Rhea").unwrap();
    let layer = |kind, range, faces| Layer {
        kind,
        face: size,
        range,
        faces,
    };
    let map = Map {
        body,
        layers: vec![
            layer(Kind::Colour, 1.0, std::array::from_fn(|_| grey.clone())),
            layer(Kind::Heights, range as f32, heights),
        ],
    };
    std::fs::write(folder.join(body.file()), map.encode()).unwrap();
    folder
}

/// A hill stands out over the edge of the disc by as much as it is high, and its shadow
/// falls to the side away from the Sun, as far as it should.
#[test]
fn a_hill_stands_and_throws_a_shadow() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let folder = one_hill();
    easel.planets.look_in(Some(folder.clone()));
    let mut t = moon("Rhea", None);
    let sun = -t.r.normalize();
    // The hill is where the Sun is 20 degrees high.
    let side = sun.any_orthonormal_vector();
    let (s, c) = 20f64.to_radians().sin_cos();
    let hill = sun * s + side * c;
    let z = sun.cross(side);
    let axes = [hill.cross(z), hill, z];
    t.face = t
        .face
        .map(|f| Face::moon(f.body(), axes, 0.0, Around::default()));

    // From the side: it is on the edge.
    let view = camera(&t, z, 4.0);
    easel.ready(&view, &[t], true);
    let picture = easel.draw(&view, &[t]);
    let cover = |way: DVec3, far: f64| {
        // Seen from near, the edge of a ball is a little before its middle.
        let [x, y, _] = view.place(t.r + way * (far * t.radius)).unwrap();
        picture[y as usize * SIZE.0 as usize + x as usize][3]
    };
    let edge = 1.0 / (1.0f64 - 1.0 / 16.0).sqrt();
    assert!(cover(hill, edge * 1.03) > 0.99);
    assert!(cover(hill, edge * 1.085) < 0.01);
    assert!(cover(-hill, edge * 1.03) < 0.01);

    // From above it: along the ground, away from the Sun and towards it.
    let view = camera(&t, hill, 2.0);
    let picture = easel.draw(&view, &[t]);
    // Away from the Sun.
    let away = (hill * hill.dot(sun) - sun).normalize();
    let light = |away: DVec3, degrees: f64| {
        let (s, c) = degrees.to_radians().sin_cos();
        let [x, y, _] = view.place(t.r + (hill * c + away * s) * t.radius).unwrap();
        let mut sum = 0.0;
        for j in -2..=2 {
            for i in -2..=2 {
                let (x, y) = ((x as i32 + i) as usize, (y as i32 + j) as usize);
                sum += picture[y * SIZE.0 as usize + x][1] / 25.0;
            }
        }
        sum
    };
    let shade: Vec<f32> = [-10.0, -6.0, 5.0, 8.0].map(|d| light(away, d)).to_vec();
    println!("{shade:?}");
    assert!(shade[2] < 0.05 * shade[1], "no shadow: {shade:?}");
    assert!(shade[3] < 0.05 * shade[1], "a short shadow: {shade:?}");
    assert!((shade[0] / shade[1] - 1.0).abs() < 0.35, "{shade:?}");
    // The hill's near rim stands where the Sun is 18 degrees high, and from 0.06 radii up
    // the ground is in sight for 19.4: its shadow goes on into the night. The shader takes
    // 18 steps on the way and knows the far end only roughly.
    let far = light(away, 11.0);
    assert!(far < 0.1 * shade[1], "it ends too soon: {far}, {shade:?}");
    // Beside the hill the Sun shines. How much differs from place to place by the craters.
    for aside in [z, -z].map(|z| light(z, 6.0)) {
        assert!(aside > 0.3 * shade[1], "{aside}, {shade:?}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// A moon in the ring of its planet has swept bare what is next to it, so the ring's shadow and
/// the light the ring lends do not begin with a line along its belt. Farther down the shadow is
/// there as ever.
#[test]
fn the_ring_draws_no_line_around_a_moon_in_it() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let plain = moon("Rhea", None);
    let sun = -plain.r.normalize();
    // The Sun is 12 degrees over the ring.
    let side = sun.any_orthonormal_vector();
    let up = (sun.cross(side) + sun * 0.21).normalize();
    // Beside the planet, or it would stand in its shadow.
    let from = side * (1e5 / UNIT_KM);
    let with = |shade, lends| {
        let around = Around {
            home: Some(Home {
                r: plain.r - from,
                radius: 6e4 / UNIT_KM,
                tint: [0.6, 0.5, 0.4],
                ring: Some(Hoop {
                    up,
                    from: 7e4 / UNIT_KM,
                    to: 1.4e5 / UNIT_KM,
                    shade,
                    lends,
                }),
            }),
            scar: None,
            dim: 0.0,
            line: 0.0,
            other: None,
        };
        let body = Body::named("Rhea").unwrap();
        Thing {
            face: Some(Face::moon(body, locked(from, up), 0.0, around)),
            ..plain
        }
    };
    let (ring, none) = (with(0.6, 0.62), with(0.0, 0.0));
    let view = camera(&ring, sun, 3.0);
    easel.ready(&view, &[ring], false);
    let (seen, bare) = (easel.draw(&view, &[ring]), easel.draw(&view, &[none]));
    let forth = (sun - up * sun.dot(up)).normalize();
    let ahead = up.cross(forth);
    // How much of the light is left at `high` radii over the ring, on the whole width of the belt.
    let left = |high: f64| {
        let one = |k: i32| {
            let (s, c) = (k as f64 * 0.02).sin_cos();
            let flat = (1.0 - high * high).sqrt();
            let p = ring.r + ((forth * c + ahead * s) * flat + up * high) * ring.radius;
            let [x, y, _] = view.place(p).unwrap();
            let at = y as usize * SIZE.0 as usize + x as usize;
            let light = |c: &[f32; 4]| (c[0] + c[1] + c[2]) as f64;
            light(&seen[at]) / light(&bare[at])
        };
        (-40..=40).map(one).sum::<f64>() / 81.0
    };
    let (over, under, deep) = (left(0.025), left(-0.025), left(-0.55));
    println!("light over the ring {over:.2}, under it {under:.2}, deep {deep:.2}");
    assert!((over - under) / over < 0.15, "a line: {over} {under}");
    assert!(deep < 0.5 * over, "no shadow of the ring: {deep}");
}

/// Two moons that come close to each other: one that stands in the other's Sun throws its shadow on
/// it, as wide as itself, and one behind it throws none. It came at once when the two broke.
#[test]
fn a_moon_throws_its_shadow_on_another() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let mut one = moon("Rhea", None);
    // Without the planet, which has a shadow and light of its own.
    one.face.as_mut().unwrap().around.home = None;
    let sun = -one.r.normalize();
    let side = sun.any_orthonormal_vector();
    let with = |to: DVec3| {
        let mut t = one;
        t.face.as_mut().unwrap().around.other = Some((t.r + to * t.radius, 0.5 * t.radius));
        t
    };
    let view = camera(&one, sun, 3.0);
    easel.ready(&view, &[one], false);
    let bare = easel.draw(&view, &[one]);
    let mut left = |to: DVec3, at: f64| {
        let seen = easel.draw(&view, &[with(to)]);
        let p = one.r + (side * at + sun * (1.0 - at * at).sqrt()) * one.radius;
        let [x, y, _] = view.place(p).unwrap();
        let k = y as usize * SIZE.0 as usize + x as usize;
        let light = |c: &[f32; 4]| c[0] + c[1] + c[2];
        light(&seen[k]) / light(&bare[k])
    };
    let before = sun * 2.5 + side * 0.3;
    let (middle, edge, beside) = (left(before, 0.3), left(before, 0.7), left(before, -0.4));
    let behind = left(-before, 0.3);
    println!(
        "light in the shadow {middle:.3}, near its edge {edge:.3}, beside {beside:.3}, {behind:.3}"
    );
    assert!(middle < 0.1 && edge < 0.1, "no shadow: {middle} {edge}");
    assert!(
        beside > 0.99 && behind > 0.99,
        "a shadow where none is: {beside} {behind}"
    );
}

/// What fell on it glows where it fell, seen by night.
#[test]
fn a_mark_glows_where_it_is() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let night = moon("Rhea", None).r.normalize();
    let to = (night + night.any_orthonormal_vector() * 0.3).normalize();
    let scar = |hot| Scar {
        to,
        radius: 0.12,
        hot,
        there: 1.0,
    };
    let t = moon("Rhea", Some(scar(1.0)));
    let view = camera(&t, night, 4.0);
    easel.ready(&view, &[t], false);
    let hot = easel.draw(&view, &[t]);
    let cold = easel.draw(&view, &[moon("Rhea", Some(scar(0.0)))]);
    let (mut sum, mut at) = (0.0, [0.0; 2]);
    for (i, (a, b)) in hot.iter().zip(&cold).enumerate() {
        let light = (a[0] - b[0]).max(0.0) as f64;
        sum += light;
        at[0] += light * ((i % SIZE.0 as usize) as f64 + 0.5);
        at[1] += light * ((i / SIZE.0 as usize) as f64 + 0.5);
    }
    let [x, y, _] = view.place(t.r + to * t.radius).unwrap();
    let off = (at[0] / sum - x).hypot(at[1] / sum - y);
    assert!(sum > 10.0 && off < 0.05 * view.pixels(&t), "{sum}, {off}");
}

/// A few pixels wide it is a dot, brightest in its middle, and no ring. One that the player
/// threw is dark by night at that size too.
#[test]
fn a_tiny_moon_is_a_dot_and_no_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let real = moon("Rhea", None);
    let mut own = real;
    own.who = Who::Own(3);
    let night = real.r.normalize();
    let side = night.any_orthonormal_vector();
    for (t, name) in [(real, "a real one"), (own, "a thrown one")] {
        for (from, day) in [(side * 0.3 - night, true), (side * 0.02 + night, false)] {
            for want in [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 6.0] {
                let far = 100.0 * camera(&t, from, 100.0).pixels(&t) / want;
                let view = camera(&t, from, far);
                easel.ready(&view, &[t], false);
                let picture = easel.draw(&view, &[t]);
                let [x, y, _] = view.place(t.r).unwrap();
                let (mut middle, mut around) = (0.0f32, 0.0f32);
                for j in -9..=9i32 {
                    for i in -9..=9i32 {
                        let (px, py) = (x as i32 + i, y as i32 + j);
                        let p = picture[(py * SIZE.0 as i32 + px) as usize];
                        let off = (px as f64 + 0.5 - x).hypot(py as f64 + 0.5 - y);
                        if off < 0.75 {
                            middle = middle.max(p[1]);
                        } else if off > 0.8 * want {
                            around = around.max(p[1]);
                        }
                    }
                }
                println!(
                    "{name}, day {day}, {want} pixels: {middle} in the middle, {around} around"
                );
                if day {
                    assert!(middle > 0.03, "{name}, {want} pixels: nothing there");
                    assert!(around <= 1.05 * middle, "{name}, {want} pixels: a ring");
                } else if matches!(t.who, Who::Own(_)) {
                    assert!(
                        middle.max(around) < 0.02,
                        "{name}, {want} pixels: light by night"
                    );
                } else if want < 2.0 {
                    assert!(
                        around <= 1.05 * middle,
                        "{name}, {want} pixels: a ring by night"
                    );
                }
            }
        }
    }
}

/// One that is held by night has a thin line around it, and by day it looks as ever.
#[test]
fn a_moon_in_the_hand_has_a_line_by_night_alone() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let bare = moon("Rhea", None);
    let mut held = bare;
    let mut face = held.face.unwrap();
    face.around.line = 1.0;
    held.face = Some(face);
    let night = bare.r.normalize();
    for (from, by_night) in [(night, true), (-night, false)] {
        let view = camera(&bare, from, 6.0);
        easel.ready(&view, &[bare], false);
        let without = easel.draw(&view, &[bare]);
        let with = easel.draw(&view, &[held]);
        let [x, y, _] = view.place(bare.r).unwrap();
        let large = view.pixels(&bare);
        let (mut line, mut within) = (0, 0);
        for (i, (a, b)) in with.iter().zip(&without).enumerate() {
            if a[2] - b[2] > 0.03 {
                let dx = (i % SIZE.0 as usize) as f64 + 0.5 - x;
                let dy = (i / SIZE.0 as usize) as f64 + 0.5 - y;
                line += 1;
                within += i32::from(dx.hypot(dy) < 0.90 * large);
            }
        }
        println!("night {by_night}: {line} pixels of a line, {large} large, {within} within");
        let round = std::f64::consts::TAU * large;
        if by_night {
            assert!(f64::from(line) > 0.7 * round && f64::from(line) < 3.0 * round);
            assert_eq!(within, 0);
        } else {
            assert!(f64::from(line) < 0.05 * round, "{line}");
        }
    }
}

/// Files name a body by its number: those that are there stay as they are.
#[test]
fn numbers_of_bodies_stay() {
    let of = |name| Body::named(name).unwrap().number();
    assert_eq!([of("Mercury"), of("Moon"), of("Mimas")], [0, 3, 9]);
    assert_eq!([of("Callisto"), of("Charon")], [19, 29]);
    assert_eq!(MOONS.len(), 60);
}

/// Whoever closes the window while maps are on their way has not to wait for a thread
/// that waits for somebody to take them.
#[test]
fn a_map_that_nobody_takes_ends_its_thread() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let t = moon("Rhea", None);
    let view = camera(&t, DVec3::X, 4.0);
    // Begins with all of them, and takes little of it.
    easel.planets.hand_over(1000, true);
    easel.draw(&view, &[t]);
    easel.planets.stop_loading();
    crate::render::beside::wait();
}

/// Eight moons with eight faces go round for two tries' time: a face that has become sharp
/// stays so while all are in the picture, however little memory there is.
/// `COSMOS_CARD_GB` says how much.
#[test]
fn eight_faces_do_not_flicker() {
    use crate::render::thrown::{Middle, Own, view};
    use cosmos_reference::moons::disc_radius;
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    if !has_folder() {
        eprintln!("NOT TESTED: there are no sharp maps");
        return;
    }
    let middle = Middle {
        r: DVec3::ZERO,
        axes: DVec3::AXES,
        long: 1.0,
        planet: 0.4,
        ring: [0.5, 1.0],
        tint: [0.6, 0.5, 0.4],
        shade: 0.8,
        dim: 0.002,
    };
    let masses = [
        1.29e-4, 1.29e-4, 1.29e-4, 1.29e-4, 2.29e-5, 2.29e-5, 2.29e-5, 4.06e-6,
    ];
    let at = |frame: usize| {
        let one = |(k, gm): (usize, &f64)| {
            let turn = (k as f64 + frame as f64 / 400.0) * std::f64::consts::TAU / 8.0;
            Own {
                id: k as u32 + 1,
                at: DVec3::new(turn.cos(), turn.sin(), 0.0) * 0.5,
                radius: disc_radius(*gm),
                face: disc_radius(*gm),
            }
        };
        let all: Vec<_> = masses.iter().enumerate().map(one).collect();
        middle.things(&all, &[], None)
    };
    let (up, right) = (glam::Vec3::Y, glam::Vec3::X);
    let seen = view(glam::Vec3::Z * 1.2, (right, up), [0.8, 0.45], SIZE);
    let bodies: Vec<_> = at(0).iter().map(|t| t.face.unwrap().body()).collect();
    let mut easel = Easel::new(ctx);
    easel.planets.look_in(folder());
    let free = || ctx.free_memory(u64::MAX).unwrap_or(0) >> 20;
    let (before, mut most, mut longest) = (free(), 0, 0.0f64);
    let mut sharp = vec![false; 8];
    let mut lost = vec![];
    for frame in 0..2 * AGAIN as usize + 600 {
        let begun = Instant::now();
        easel.draw(&seen, &at(frame));
        if frame > 0 {
            longest = longest.max(begun.elapsed().as_secs_f64() * 1e3);
        }
        most = most.max(easel.planets.bytes());
        for (k, body) in bodies.iter().enumerate() {
            let now = easel.planets.is_sharp(*body);
            if sharp[k] && !now {
                lost.push((frame, body.name()));
            }
            if now && !sharp[k] {
                println!(
                    "frame {frame}: {} is sharp, {} MB",
                    body.name(),
                    easel.planets.bytes() >> 20
                );
            }
            sharp[k] = now;
        }
        // The threads that read get time, as in a window.
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    for (body, sharp) in bodies.iter().zip(&sharp) {
        println!("{}: sharp {sharp}, {:?}", body.name(), trouble(*body));
        assert!(*sharp || trouble(*body).as_deref() == Some(SHORT));
    }
    println!(
        "free {before} MB, then {} MB; maps {} MB at most; longest {longest:.1} ms",
        free(),
        most >> 20
    );
    assert_eq!(lost, []);
}
