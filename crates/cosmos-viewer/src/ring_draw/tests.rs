//! What the card makes of the ring, against f64.

use super::*;
use crate::render::flight::Flight;
use crate::render::planet_draw::tests::{Easel, SIZE, camera, thing};
use crate::render::ring_map::{dark, film, lit, phase, through};
use crate::test_gpu;
use std::f64::consts::PI;
use std::time::Instant;

/// 22 December 2026.
const DAY: f64 = 2_461_396.5;

fn saturn(date: f64) -> Thing {
    thing(World::Saturn, date)
}

fn light(c: &[f32]) -> f64 {
    0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64
}

/// The way from Saturn that is so high over the ring (below zero: on the south
/// side) and so far round from the Sun, in degrees.
fn way(t: &Thing, high: f64, round: f64) -> DVec3 {
    let north = axes(&t.face.unwrap())[2];
    let sun = -t.r.normalize();
    let to = (sun - north * north.dot(sun)).normalize();
    let ((s, c), (sr, cr)) = (high.to_radians().sin_cos(), round.to_radians().sin_cos());
    (to * cr + north.cross(to) * sr) * c + north * s
}

/// Where a line of sight meets the ring's plane, and what is known of that place.
struct Met {
    /// From Saturn, in kilometres.
    at: DVec3,
    /// Sines of the heights of the eye and of the Sun over the ring there.
    eye: f64,
    sun: f64,
    /// Degrees between Sun and eye.
    angle: f64,
    same_side: bool,
    /// Degrees between Saturn and the eye, as seen from there, and radians along the plane
    /// between it and the Sun, as seen from Saturn.
    to_saturn: f64,
    from_noon: f64,
    /// Saturn stands before it.
    hidden: bool,
}

/// Is the way from `from` along `to` blocked by Saturn? In kilometres.
fn blocked(axes: &[DVec3; 3], from: DVec3, to: DVec3, no_farther: f64) -> bool {
    let (wide, high) = radii_km(World::Saturn);
    let round = |v: DVec3| {
        DVec3::new(
            v.dot(axes[0]) / wide,
            v.dot(axes[1]) / wide,
            v.dot(axes[2]) / high,
        )
    };
    let (e, d) = (round(from), round(to));
    let (a, b, c) = (d.dot(d), e.dot(d), e.dot(e) - 1.0);
    let root = b * b - a * c;
    root > 0.0 && {
        let near = (-b - root.sqrt()) / a;
        near > 0.0 && near < no_farther
    }
}

fn meet(view: &View, t: &Thing, px: (f64, f64)) -> Option<Met> {
    let axes = axes(&t.face.unwrap());
    let ray = view.ray(px).normalize();
    let from = (view.eye - t.r) * UNIT_KM;
    let far = -axes[2].dot(from) / axes[2].dot(ray);
    if far <= 0.0 {
        return None;
    }
    let at = from + ray * far;
    let sun = -t.r.normalize();
    Some(Met {
        at,
        eye: axes[2].dot(ray).abs(),
        sun: axes[2].dot(sun).abs(),
        angle: (-ray).angle_between(sun).to_degrees(),
        same_side: axes[2].dot(sun) * axes[2].dot(from) > 0.0,
        to_saturn: at.angle_between(ray).to_degrees(),
        from_noon: (at.normalize().dot(sun)).clamp(-1.0, 1.0).acos(),
        hidden: blocked(&axes, from, ray, far),
    })
}

/// The mean of `of` over a pixel.
fn over_a_pixel(view: &View, t: &Thing, (x, y): (usize, usize), of: impl Fn(&Met) -> f64) -> f64 {
    const N: usize = 9;
    let part = |k: usize| (k as f64 + 0.5) / N as f64;
    let all = (0..N * N).filter_map(|k| {
        let px = (x as f64 + part(k % N), y as f64 + part(k / N));
        meet(view, t, px).map(|m| of(&m))
    });
    all.sum::<f64>() / (N * N) as f64
}

/// Pixels of the ring that are far from Saturn's edge and shadow.
fn clear(view: &View, t: &Thing) -> Vec<(usize, usize)> {
    let axes = axes(&t.face.unwrap());
    let sun = -t.r.normalize();
    let all = (0..SIZE.0 as usize).step_by(7);
    let all = all.flat_map(|x| (0..SIZE.1 as usize).step_by(5).map(move |y| (x, y)));
    all.filter(|(x, y)| {
        let near = [(0.0, 0.0), (-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0)];
        near.iter().all(|(a, b)| {
            meet(view, t, (*x as f64 + 0.5 + a, *y as f64 + 0.5 + b)).is_some_and(|m| {
                let r = m.at.length();
                (74_500.0..140_600.0).contains(&r)
                    && !m.hidden
                    && !blocked(&axes, m.at, sun, f64::INFINITY)
            })
        })
    })
    .collect()
}

/// Light of the ring where a line of sight meets it, in the Sun.
fn light_there(ring: &Today, m: &Met) -> f64 {
    let r = m.at.length();
    let tau = ring.ice_at(r);
    let own = ring.bright_at(r) * light(&ring.colour_at(r).map(|x| x as f32));
    // Hedman and Stark 2015, for Saturn's G ring.
    let cos = -m.angle.to_radians().cos();
    let one = |(g, w): (f64, f64)| w * (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).powf(1.5);
    let grains = [(0.995, 0.643), (0.665, 0.176), (0.035, 0.181)].map(one);
    let dust = DUST as f64 * grains.iter().sum::<f64>().min(40.0);
    let dust = if r > F_RING { 10.0 * dust } else { dust };
    let back = own * phase(m.angle);
    // Saturn's day side, a ball half as bright as white.
    let far = r / radius();
    let day = (m.from_noon.sin() + (PI - m.from_noon) * m.from_noon.cos()) / PI;
    let gold = stronger(ring.colour_at(r)).map(|x| x * ring.bright_at(r));
    let gold = 0.2126 * gold[0] + 0.7152 * 0.84 * gold[1] + 0.0722 * 0.60 * gold[2];
    let shone = 0.33 * day / (far * far) * 0.10 * (1.0 - through(tau, m.eye));
    let shone = shone * gold * phase(m.to_saturn);
    if m.same_side {
        let c = lit(tau, m.sun, m.eye);
        film(back * c) + dust * c + shone
    } else {
        let c = dark(tau, m.sun, m.eye);
        back * (c + ring.more_at(r) * m.sun) + dust * c + shone
    }
}

fn today() -> Today {
    Today::decode(FILE).unwrap()
}

/// The ring hides as much of what is behind it, and throws back as much light on
/// both of its sides, as the formulas give for what was measured there.
#[test]
fn light_and_opacity_are_those_of_the_formulas() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    easel.ring = true;
    let ring = today();
    let t = saturn(DAY);
    for (high, round) in [(-20.0, 40.0), (-65.0, 80.0), (30.0, 60.0), (-7.0, 20.0)] {
        let view = camera(&t, way(&t, high, round), 6.0);
        let picture = easel.draw(&view, &[t]);
        let bright = 1.75 * exposure(view.eye - t.r, -t.r);
        let (mut hides, mut lights) = (vec![], vec![]);
        for (x, y) in clear(&view, &t) {
            let c = picture[y * SIZE.0 as usize + x];
            let tau = |m: &Met| ring.ice_at(m.at.length());
            let open = over_a_pixel(&view, &t, (x, y), |m| through(tau(m), m.eye));
            hides.push((c[3] as f64 - (1.0 - open)).abs());
            let made = over_a_pixel(&view, &t, (x, y), |m| light_there(&ring, m));
            lights.push(((light(&c) / bright - made).abs(), made));
        }
        assert!(hides.len() > 800, "{} pixels", hides.len());
        hides.sort_by(f64::total_cmp);
        let at = |all: &[f64], x: f64| all[(all.len() as f64 * x) as usize];
        let mean = lights.iter().map(|l| l.1).sum::<f64>() / lights.len() as f64;
        let mut off: Vec<f64> = lights.iter().map(|l| l.0 / mean).collect();
        off.sort_by(f64::total_cmp);
        println!(
            "{high} over, {round} round: opacity off by {:.4}, {:.4} at 95%; light by {:.3} of \
             its mean, {:.3} at 95%",
            at(&hides, 0.5),
            at(&hides, 0.95),
            at(&off, 0.5),
            at(&off, 0.95)
        );
        assert!(at(&hides, 0.5) < 0.015 && at(&hides, 0.95) < 0.15);
        assert!(at(&off, 0.5) < 0.04 && at(&off, 0.95) < if high < 0.0 { 0.2 } else { 0.5 });
    }
}

/// Along the ring's long axis in the picture, the gaps are where f64 has them.
#[test]
fn gaps_are_at_their_distance_in_the_picture() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    easel.ring = true;
    let ring = today();
    let t = saturn(DAY);
    // From straight above, with the A ring large: a pixel is some 40 km.
    let from = way(&t, -80.0, 90.0);
    let far = 1.9;
    let mut f = Flight::new();
    let axes = axes(&t.face.unwrap());
    let to = axes[0] * (128_000.0 / UNIT_KM);
    let eye = t.r + to + from.normalize() * (far * t.radius * 0.35);
    f.look_from(eye, t.r + to, [0.0; 2]);
    let view = f.view(SIZE);
    let picture = easel.draw(&view, &[t]);
    let y = SIZE.1 as usize / 2;
    let row = |x: usize| picture[y * SIZE.0 as usize + x][3] as f64;
    let at = |x: f64| meet(&view, &t, (x, y as f64 + 0.5)).unwrap().at.length();
    let wide = (at(481.0) - at(480.0)).abs();
    println!(
        "{wide:.0} km a pixel, from {:.0} to {:.0}",
        at(0.0),
        at(959.0)
    );
    // Where what is hidden passes half of what is hidden beside the gap.
    let mut seen = 0;
    for (name, r, outward) in [
        ("Cassini Division, outer edge", 122_066.0, true),
        ("Encke gap, inner edge", 133_424.0, false),
        ("Encke gap, outer edge", 133_745.0, true),
    ] {
        let x = (0..SIZE.0 as usize)
            .min_by(|a, b| {
                let off = |x: usize| (at(x as f64 + 0.5) - r).abs();
                off(*a).total_cmp(&off(*b))
            })
            .unwrap();
        if !(8..952).contains(&x) {
            continue;
        }
        let sums = |k: usize| {
            let m = over_a_pixel(&view, &t, (k, y), |m| {
                1.0 - through(ring.ice_at(m.at.length()), m.eye)
            });
            (row(k), m)
        };
        let some: Vec<(f64, f64)> = (x - 6..=x + 6).map(sums).collect();
        let off = some.iter().map(|s| (s.0 - s.1).abs()).fold(0.0, f64::max);
        println!("{name}: off by {off:.3} at most, outward {outward}");
        // Half a pixel off at such an edge would be a quarter.
        assert!(off < 0.12, "{name}: {some:?}");
        seen += 1;
    }
    assert!(seen >= 2, "the gaps are in the picture");
}

/// The shadow of a player's moon on the ring: as wide as the moon and as long as the Sun's
/// height has it, wherever one looks from, and soft only as far as the Sun is wide.
#[test]
fn a_moon_throws_its_shadow_where_it_should() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let now = RingNow::default();
    // The Sun 9 degrees high, and farther north later.
    for (k, days) in [0.0, 1_700.0, 3_400.0].into_iter().enumerate() {
        let t = saturn(DAY + days);
        let sun = -t.r.normalize();
        let axes = axes(&t.face.unwrap());
        let side = 1f64.copysign(axes[2].dot(sun));
        // In the dense B ring, away from Saturn's shadow.
        let round = way(&t, 0.0, 50.0);
        let moon = Thing {
            r: t.r + round * (108_000.0 / UNIT_KM),
            radius: 1_500.0 / UNIT_KM,
            ..t
        };
        let sine = axes[2].dot(sun).abs();
        // Not right against the Sun: there most of the ring's light is Saturn's.
        for (high, turn) in [(50.0, 0.0), (35.0, 90.0), (40.0, 125.0), (12.0, 250.0)] {
            let eye = moon.r + way(&t, side * high, turn) * (40_000.0 / UNIT_KM);
            let mut f = Flight::new();
            f.look_from(eye, moon.r, [0.0; 2]);
            let view = f.view(SIZE);
            let [without, with] = [&[][..], &[moon][..]].map(|moons| {
                let band = band(&now, &view, &t, sun, 0.0, moons, false).expect("in view");
                easel.only_ring(&view, Some(&band))
            });
            // The share of its light that each pixel has lost, against that of the rays
            // from there to the Sun that meet the moon.
            let middle = (moon.r - t.r) * UNIT_KM;
            let radius = moon.radius * UNIT_KM;
            let mut all = vec![];
            for i in 0..with.len() {
                let (x, y) = (i % SIZE.0 as usize, i / SIZE.0 as usize);
                let day = light(&without[i]);
                let Some(m) = meet(&view, &t, (x as f64 + 0.5, y as f64 + 0.5)) else {
                    continue;
                };
                // Not where the moon itself is before it.
                let ray = view.ray((x as f64 + 0.5, y as f64 + 0.5)).normalize();
                let to = (moon.r - view.eye) * UNIT_KM;
                let past = (to - ray * to.dot(ray)).length();
                let r = m.at.length();
                if day <= 0.0 || past < 1.05 * radius || !(100_000.0..116_500.0).contains(&r) {
                    continue;
                }
                let is = 1.0 - light(&with[i]) / day;
                let shade = over_a_pixel(&view, &t, (x, y), |m| {
                    let to = middle - m.at;
                    let along = to.dot(sun);
                    let hits = along > 0.0 && (to - sun * along).length() < radius;
                    if hits { 1.0 } else { 0.0 }
                });
                all.push((is, shade, m.at - middle));
            }
            // Saturn shines into the shade: what is left there is no fault of its shape.
            let mut deep: Vec<f64> = all.iter().filter(|a| a.1 == 1.0).map(|a| a.0).collect();
            deep.sort_by(f64::total_cmp);
            let deep = deep[deep.len() / 2];
            let flat = (sun - axes[2] * axes[2].dot(sun)).normalize();
            let (mut lost, mut due, mut wrong, mut long, mut wide) = (0.0, 0.0, 0, 0f64, 0f64);
            // As wide as the rays have it, where the moon does not stand before it.
            let mut wide_due = 0f64;
            for (is, shade, from) in all {
                let is = is / deep;
                lost += is;
                due += shade;
                wrong += ((is - shade).abs() > 0.5) as usize;
                let aside = from.dot(axes[2].cross(flat)).abs();
                if is > 0.5 {
                    long = long.max(-from.dot(flat));
                    wide = wide.max(aside);
                }
                if shade > 0.5 {
                    wide_due = wide_due.max(aside);
                }
            }
            let what = format!(
                "Sun {:.1} degrees high, eye {high} high and {turn} round: {lost:.1} pixels of \
                 shadow where {due:.1} should be, {wrong} wrong; {:.2} radii long (its length \
                 is {:.2}), {:.2} wide; {:.2} of the light gone",
                sine.asin().to_degrees(),
                long / radius,
                1.0 / sine,
                wide / radius,
                deep,
            );
            println!("{k}: {what}");
            assert!(due > 30.0, "{what}");
            assert!(deep > 0.6, "{what}");
            assert!((lost / due - 1.0).abs() < 0.03, "{what}");
            assert!((long / radius * sine - 1.0).abs() < 0.05, "{what}");
            assert!((wide / wide_due - 1.0).abs() < 0.03, "{what}");
            assert!((wrong as f64) < 1.0 + 0.01 * due, "{what}");
        }
    }
}

/// Saturn's shadow ends on the ring where f64 has it, and the ring's shadow lies
/// on Saturn as dark as the ring there is thick.
#[test]
fn shadows_end_where_they_should() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    easel.ring = true;
    let ring = today();
    for k in 0..4 {
        // Different seasons: the Sun 9 degrees south, and farther north later.
        let t = saturn(DAY + k as f64 * 1_700.0);
        let north = axes(&t.face.unwrap())[2];
        let sun = -t.r.normalize();
        let side = 1f64.copysign(north.dot(sun));
        let view = camera(&t, way(&t, side * 60.0, 120.0), 6.0);
        easel.ready(&view, &[t], false);
        let picture = easel.draw(&view, &[t]);
        let axes = axes(&t.face.unwrap());
        let shade = |x: f64, y: f64| {
            meet(&view, &t, (x, y))
                .filter(|m| !m.hidden)
                .map(|m| blocked(&axes, m.at, sun, f64::INFINITY))
        };
        // Along rows and columns: where the dense B ring goes dark, to a part of a
        // pixel.
        let bright = 1.75 * exposure(view.eye - t.r, -t.r);
        let (mut most, mut edges) = (0.0f64, 0);
        for (i, down) in (0..picture.len())
            .step_by(3)
            .flat_map(|i| [(i, false), (i, true)])
        {
            let (x, y) = (i % SIZE.0 as usize, i / SIZE.0 as usize);
            if !(4..SIZE.0 as usize - 4).contains(&x) || !(4..SIZE.1 as usize - 4).contains(&y) {
                continue;
            }
            // `a` pixels along, `b` to the side.
            let px = |a: f64, b: f64| {
                let (a, b) = if down { (b, a) } else { (a, b) };
                (x as f64 + 0.5 + a, y as f64 + 0.5 + b)
            };
            let c = |a: f64, b: f64| {
                let (x, y) = px(a, b);
                shade(x, y)
            };
            let (a, b) = (c(-0.5, 0.0), c(0.5, 0.0));
            if a == b || a.is_none() || b.is_none() {
                continue;
            }
            let dense = (-3..=3).all(|k| {
                let r = meet(&view, &t, px(k as f64, 0.0)).map_or(0.0, |m| m.at.length());
                (100_000.0..116_500.0).contains(&r)
            });
            // An edge that lies along the way has no place on it.
            let whole = [(-3.0, a), (3.0, b)]
                .iter()
                .all(|(k, is)| [-1.5, 0.0, 1.5].iter().all(|side| c(*k, *side) == *is));
            if !dense || !whole {
                continue;
            }
            let light_at = |k: i32| {
                let (x, y) = px(k as f64, 0.0);
                light(&picture[y as usize * SIZE.0 as usize + x as usize])
            };
            let (dim, day) = match a {
                Some(true) => (light_at(-3), light_at(3)),
                _ => (light_at(3), light_at(-3)),
            };
            assert!(dim < 0.05 * day, "{dim} in the shade, {day} beside it");
            // Seven pixels hold as much light as the parts of them in the Sun give.
            let there = |k: i32| {
                let (x, y) = px(k as f64, 0.0);
                over_a_pixel(&view, &t, (x as usize, y as usize), |m| {
                    match blocked(&axes, m.at, sun, f64::INFINITY) {
                        true => 0.0,
                        false => light_there(&ring, m),
                    }
                })
            };
            let edge = (-3..=3)
                .map(|k| light_at(k) / bright - there(k))
                .sum::<f64>();
            let edge = edge / (day / bright);
            most = most.max(edge.abs());
            edges += 1;
        }
        println!("Saturn's shadow, {k}: {edges} edges, off by {most:.2} pixels at most");
        assert!(edges > 10 && most < 0.4, "{edges} edges, {most}");

        // The ring's shadow: the same picture without a ring to compare.
        let view = camera(&t, way(&t, -side * 25.0, 20.0), 4.0);
        easel.ready(&view, &[t], false);
        easel.ring = false;
        let with = easel.draw(&view, &[t]);
        let mut bare = Easel::new(ctx);
        let none = Ice {
            wide: 16,
            round: 1,
            to: crate::render::ring_map::TO,
            tau: vec![0.0; 16],
        };
        bare.now = RingNow::filled(none);
        bare.ready(&view, &[t], false);
        let without = bare.draw(&view, &[t]);
        easel.ring = true;
        let (wide, high) = radii_km(World::Saturn);
        let from = (view.eye - t.r) * UNIT_KM;
        let mut off = vec![];
        for (i, (a, b)) in with.iter().zip(&without).enumerate().step_by(3) {
            let (x, y) = (i % SIZE.0 as usize, i / SIZE.0 as usize);
            // What comes through the ring towards this pixel, the mean of nine.
            let open = |px: (f64, f64)| -> Option<f64> {
                let ray = view.ray(px).normalize();
                let round = |v: DVec3| {
                    let own = axes.map(|a| a.dot(v));
                    DVec3::new(own[0] / wide, own[1] / wide, own[2] / high)
                };
                let (e, d) = (round(from), round(ray));
                let (a, b, c) = (d.dot(d), e.dot(d), e.dot(e) - 1.0);
                let root = b * b - a * c;
                if root <= 0.0 {
                    return None;
                }
                let p = from + ray * ((-b - root.sqrt()) / a);
                let n = p - axes[2] * axes[2].dot(p) * (1.0 - (wide / high).powi(2));
                if n.normalize().dot(sun) < 0.15 || n.normalize().dot(-ray) < 0.25 {
                    return None;
                }
                let far = -axes[2].dot(p) / axes[2].dot(sun);
                if far <= 0.0 {
                    return Some(1.0);
                }
                // The Sun is a disc.
                let soft = |d: f64| {
                    let r = (p + sun * (far * (1.0 + d))).length();
                    through(ring.ice_at(r), axes[2].dot(sun).abs())
                };
                Some((soft(-2e-3) + soft(0.0) + soft(2e-3)) / 3.0)
            };
            let parts = [-0.33, 0.0, 0.33];
            let all: Option<Vec<f64>> = parts
                .iter()
                .flat_map(|a| parts.map(|b| (x as f64 + 0.5 + a, y as f64 + 0.5 + b)))
                .map(open)
                .collect();
            let (Some(all), true) = (all, light(b) > 0.05) else {
                continue;
            };
            let mean = all.iter().sum::<f64>() / 9.0;
            off.push((light(a) / light(b) - mean).abs());
        }
        off.sort_by(f64::total_cmp);
        let at = |x: f64| off[(off.len() as f64 * x) as usize];
        println!(
            "The ring's on Saturn, {k}: {} places, off by {:.3}, {:.3} at 95%",
            off.len(),
            at(0.5),
            at(0.95)
        );
        assert!(off.len() > 2_000 && at(0.5) < 0.03 && at(0.95) < 0.2);
    }
}

/// From one side to the other through the ring's plane: numbers everywhere, less
/// and less light, nearly none in the plane itself, and none of it flickers.
#[test]
fn from_the_side_it_is_a_line_and_then_nothing() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    easel.ring = true;
    let t = saturn(DAY);
    let sum = |picture: &[[f32; 4]]| -> f64 {
        let good = |c: &[f32; 4]| c.iter().all(|x| x.is_finite() && *x >= 0.0) && c[3] <= 1.0;
        let bad = picture.iter().position(|c| !good(c));
        assert!(bad.is_none(), "{:?}", bad.map(|k| picture[k]));
        picture.iter().map(|c| c[3] as f64).sum()
    };
    let only = |easel: &mut Easel, view: &View| {
        let band = band(&RingNow::default(), view, &t, -t.r, 0.0, &[], false);
        easel.only_ring(view, band.as_ref())
    };
    for far in [2.6, 5.0, 14.0] {
        let mut last = f64::INFINITY;
        let mut whole = 0.0;
        for high in [
            8.0, 4.0, 2.0, 1.0, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01, 1e-3, 1e-5, 0.0,
        ] {
            let mut both = vec![];
            for side in [-1.0, 1.0] {
                let view = camera(&t, way(&t, side * high, 40.0), far);
                both.push(sum(&only(&mut easel, &view)));
            }
            let hides = 0.5 * (both[0] + both[1]);
            // The same from both sides.
            let off = (both[0] - both[1]).abs() / hides.max(3.0);
            assert!(off < 0.03, "{far}, {high}: {both:?}");
            assert!(
                high > 0.6 || hides < last * 1.001 + 0.01,
                "{far}, {high}: {hides} after {last}"
            );
            if high == 8.0 {
                whole = hides;
            }
            last = hides;
        }
        println!("{far} radii away: {whole:.0} pixels hidden, {last:.2} in its plane");
        assert!(last < 0.004 * whole, "{last} of {whole}");
        // Beside its plane, moved by parts of a pixel: no flicker.
        for high in [-0.3, -0.03] {
            let steady: Vec<f64> = (0..24)
                .map(|k| {
                    let from = way(&t, high, 40.0);
                    let pixel = camera(&t, from, far).pixel();
                    let mut f = Flight::new();
                    let past = [pixel * k as f64 * 0.137, pixel * k as f64 * 0.093];
                    f.look_from(t.r + from * (far * t.radius), t.r, past);
                    sum(&only(&mut easel, &f.view(SIZE)))
                })
                .collect();
            let mean = steady.iter().sum::<f64>() / 24.0;
            let off = steady.iter().map(|x| (x / mean - 1.0).abs());
            let off = off.fold(0.0, f64::max);
            println!(
                "  {high} degrees over it: {mean:.1} pixels hidden, off by {:.2}%",
                off * 100.0
            );
            assert!(off < 0.02, "{far}, {high}: {off}");
        }
    }
}

/// From afar the ring keeps its light while the camera moves by parts of a pixel,
/// and has as much of it for its size as from close by.
#[test]
fn from_afar_it_does_not_shimmer() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let t = saturn(DAY);
    let from = way(&t, -20.0, 40.0);
    let per_area = |easel: &mut Easel, far: f64, k: f64| {
        let pixel = camera(&t, from, far).pixel();
        let mut f = Flight::new();
        f.look_from(
            t.r + from * (far * t.radius),
            t.r,
            [pixel * k * 0.137, pixel * k * 0.071],
        );
        let view = f.view(SIZE);
        let band = band(&RingNow::default(), &view, &t, -t.r, 0.0, &[], false);
        let picture = easel.only_ring(&view, band.as_ref());
        let sum: f64 = picture.iter().map(|c| light(c)).sum();
        // Its light goes by the square of its size.
        sum / view.pixels(&t).powi(2)
    };
    let near = per_area(&mut easel, 30.0, 0.0);
    for radius in [3.0, 6.0, 12.0, 30.0] {
        let far = 1.0 / (radius * camera(&t, from, 4.0).pixel());
        let all: Vec<f64> = (0..24)
            .map(|k| per_area(&mut easel, far, k as f64))
            .collect();
        let mean = all.iter().sum::<f64>() / 24.0;
        let off = all
            .iter()
            .map(|x| (x / mean - 1.0).abs())
            .fold(0.0, f64::max);
        println!(
            "Saturn {radius} pixels: {:.2}% of shimmer, {:.3} of the light from close by",
            off * 100.0,
            mean / near
        );
        // Of three pixels there are few at the edge.
        assert!(
            off < if radius < 5.0 { 0.035 } else { 0.012 },
            "{radius}: {off}"
        );
        // Small, one place stands for a whole ring, and that has less light than its
        // parts.
        let least = if radius < 10.0 { 0.65 } else { 0.9 };
        assert!((least..1.08).contains(&(mean / near)), "{radius}");
    }
}

/// A map with angles, as particles leave it: a hole in it is where it should be,
/// and lies as light on Saturn too.
#[test]
fn a_hole_in_the_map_is_a_hole_in_the_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let t = saturn(DAY);
    let (wide, round) = (2_048u32, 2_048u32);
    let hole =
        |r: f64, turn: f64| (100_000.0..112_000.0).contains(&r) && (0.6..0.9).contains(&turn);
    let ice = Ice {
        wide,
        round,
        to: crate::render::ring_map::TO,
        tau: (0..wide * round)
            .map(|k| {
                let r = Ice::middle((k % wide) as usize, wide);
                let turn = (k / wide) as f64 / round as f64 * std::f64::consts::TAU;
                let there = (92_000.0..136_000.0).contains(&r) && !hole(r, turn);
                if there { 1.5 } else { 0.0 }
            })
            .collect(),
    };
    easel.now = RingNow::filled(ice);
    let axes = axes(&t.face.unwrap());
    let view = camera(&t, way(&t, -70.0, 10.0), 5.5);
    let band = band(&easel.now, &view, &t, -t.r, 0.0, &[], false);
    let picture = easel.only_ring(&view, band.as_ref());
    let (mut open, mut full) = (0, 0);
    for y in 4..SIZE.1 as usize - 4 {
        for x in 4..SIZE.0 as usize - 4 {
            let some = [(0.0, 0.0), (-4.0, 0.0), (4.0, 0.0), (0.0, -4.0), (0.0, 4.0)];
            let kinds: Vec<Option<bool>> = some
                .iter()
                .map(|(a, b)| {
                    let m = meet(&view, &t, (x as f64 + 0.5 + a, y as f64 + 0.5 + b))?;
                    let r = m.at.length();
                    let turn = m.at.dot(axes[1]).atan2(m.at.dot(axes[0]));
                    if hole(r, turn) {
                        return Some(true);
                    }
                    ((92_500.0..135_500.0).contains(&r) && !m.hidden).then_some(false)
                })
                .collect();
            let hides = picture[y * SIZE.0 as usize + x][3];
            if kinds.iter().all(|k| *k == Some(true)) {
                assert!(hides < 0.03, "in the hole at {x}, {y}: {hides}");
                open += 1;
            } else if kinds.iter().all(|k| *k == Some(false)) {
                let m = meet(&view, &t, (x as f64 + 0.5, y as f64 + 0.5)).unwrap();
                let is = 1.0 - through(1.5, m.eye) as f32;
                assert!((hides - is).abs() < 0.03, "beside it at {x}, {y}: {hides}");
                full += 1;
            }
        }
    }
    println!("{open} pixels in the hole, {full} beside it");
    assert!(open > 300 && full > 20_000);
}

/// Numbers everywhere: low over the ice, in it, along it, from its pole and out of
/// Saturn's shadow into the Sun.
#[test]
fn no_place_is_without_a_number() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let t = saturn(DAY);
    let [x, y, north] = axes(&t.face.unwrap());
    let mut most = 0.0f32;
    for (k, out) in [77_700.0, 105_000.0, 128_000.0, 140_200.0, 155_000.0, 3e6]
        .into_iter()
        .enumerate()
    {
        for high in [0.0, 1e-6, 0.3, 12.0, 900.0, 60_000.0] {
            for side in [-1.0, 1.0] {
                let (s, c) = (k as f64 * 1.3).sin_cos();
                let at = (x * c + y * s) * out + north * (side * high);
                let eye = t.r + at / UNIT_KM;
                for past in [[0.0, 0.0], [0.7, 0.3], [2.5, -0.4], [3.1, 0.0]] {
                    let mut f = Flight::new();
                    f.look_from(eye, t.r, past);
                    let view = f.view(SIZE);
                    let Some(band) = band(&RingNow::default(), &view, &t, -t.r, 0.4, &[], false)
                    else {
                        continue;
                    };
                    let picture = easel.only_ring(&view, Some(&band));
                    let good = |c: &[f32; 4]| c.iter().all(|x| x.is_finite() && *x >= 0.0);
                    let bad = picture.iter().position(|c| !good(c));
                    assert!(bad.is_none(), "{out}, {high}, {past:?}: {bad:?}");
                    most = picture.iter().flatten().copied().fold(most, f32::max);
                }
            }
        }
    }
    println!("{most} at most");
    assert!(most < 60.0);
}

/// What Saturn and its ring cost at 1920 x 1080, on the way from afar to the end of
/// the flight, past the ring, and low over it.
#[test]
#[ignore = "a measurement"]
fn frame_times_past_the_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    const FULL: (u32, u32) = (1920, 1080);
    let mut easel = Easel::sized(ctx, FULL);
    println!("{}", ctx.adapter_summary());
    let t = saturn(DAY);
    let [x, _, north] = axes(&t.face.unwrap());
    let view = |eye: DVec3, to: DVec3| {
        let mut f = Flight::new();
        f.look_from(eye, to, [0.0; 2]);
        f.view(FULL)
    };
    let ice = x * (118_000.0 / UNIT_KM);
    type Way<'a> = Box<dyn Fn(f64) -> View + 'a>;
    let ways: [(&str, Way); 4] = [
        (
            "the flight's end",
            Box::new(|k| camera_at(&t, way(&t, -14.0, 20.0 + 30.0 * k), 4.9, FULL)),
        ),
        (
            "past it to the night side",
            Box::new(|k| camera_at(&t, way(&t, 40.0 * k - 20.0, 20.0 + 150.0 * k), 3.0, FULL)),
        ),
        (
            "low over it, to Saturn",
            Box::new(move |k| {
                let high = 30_000.0 * 0.001f64.powf(k) / UNIT_KM;
                view(t.r + ice * 1.15 - north * high, t.r + ice)
            }),
        ),
        (
            "straight down on it",
            Box::new(move |k| {
                let high = 30_000.0 * 0.001f64.powf(k) / UNIT_KM;
                view(t.r + ice - (north - x * 0.05) * high, t.r + ice)
            }),
        ),
    ];
    for ring in [false, true] {
        easel.ring = ring;
        println!(
            "{}",
            if ring {
                "Saturn and its ring"
            } else {
                "Saturn alone"
            }
        );
        for (what, at) in &ways {
            let begun = Instant::now();
            easel.time(&at(0.0), &[t]);
            while begun.elapsed().as_millis() < 300 {
                easel.time(&at(0.0), &[t]);
            }
            let mut all: Vec<f64> = (0..200)
                .map(|k| easel.time(&at(k as f64 / 199.0), &[t]))
                .collect();
            all.sort_by(f64::total_cmp);
            println!(
                "  {what:<26} median {:>6.2} ms, 95% {:>6.2}, longest {:>6.2}",
                all[100], all[190], all[199]
            );
        }
    }
}

fn camera_at(t: &Thing, from: DVec3, far: f64, size: (u32, u32)) -> View {
    let mut f = Flight::new();
    f.look_from(t.r + from.normalize() * (far * t.radius), t.r, [0.0; 2]);
    f.view(size)
}
