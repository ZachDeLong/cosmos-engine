//! Gas whose way is known (research/notes/gas.md, point 2, a to d): a shock in a
//! tube, a blast, a star at rest, orbits that turn. They need a graphics card.

use cosmos_gas::card::Card;
use cosmos_gas::double::law::{fall, given, kept};
use cosmos_gas::draw::{ANGLES, RADII, SKY, bent, shadow};
use cosmos_gas::film::Stage;
use cosmos_gas::gas::{Gas, Law, Now, Pieces, reach};
use cosmos_gas::show::Show;
use cosmos_gas::star::{Star, crystal, outermost};
use cosmos_gas::throw::Throw;
use glam::{DVec3, Vec3};
use std::f64::consts::PI;

const GAMMA: f64 = 5.0 / 3.0;

fn mean(all: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for x in all {
        sum += x;
        n += 1.0;
    }
    sum / n
}

/// Sod's tube, solved exactly (Toro 2009, chapter 4): for a place over time, density,
/// speed and pressure. Also pressure and speed between, and the shock's speed.
struct Tube {
    p: f64,
    v: f64,
    shock: f64,
}

const LEFT: (f64, f64) = (1.0, 1.0);
const RIGHT: (f64, f64) = (0.125, 0.1);

impl Tube {
    fn new() -> Self {
        let sound = |(rho, p): (f64, f64)| (GAMMA * p / rho).sqrt();
        // How fast the gas goes behind a fan that has fallen to p, and behind a shock.
        let fan = |p: f64| {
            let power = (GAMMA - 1.0) / (2.0 * GAMMA);
            2.0 * sound(LEFT) / (GAMMA - 1.0) * (1.0 - (p / LEFT.1).powf(power))
        };
        let shock = |p: f64| {
            let a = 2.0 / ((GAMMA + 1.0) * RIGHT.0);
            let b = (GAMMA - 1.0) / (GAMMA + 1.0) * RIGHT.1;
            (p - RIGHT.1) * (a / (p + b)).sqrt()
        };
        let (mut low, mut high) = (RIGHT.1, LEFT.1);
        for _ in 0..80 {
            let p = 0.5 * (low + high);
            if fan(p) > shock(p) {
                low = p;
            } else {
                high = p;
            }
        }
        let p = low;
        let ratio = p / RIGHT.1;
        let up = (GAMMA + 1.0) / (2.0 * GAMMA) * ratio + (GAMMA - 1.0) / (2.0 * GAMMA);
        Self {
            p,
            v: fan(p),
            shock: sound(RIGHT) * up.sqrt(),
        }
    }
}

#[test]
fn a_shock_in_a_tube_goes_as_it_must() {
    let card = Card::new().expect("a graphics card");
    // The tube is a block without walls. Its middle does not know that yet.
    let half = DVec3::new(0.9, 0.45, 0.45);
    let one = 1.0 / 400_000.0;
    let mut place = vec![];
    let mut speed = vec![];
    for (side, (rho, p)) in [(-1.0, LEFT), (1.0, RIGHT)] {
        for x in crystal(half, rho / one) {
            if x.x * side > 0.0 {
                let h = reach(1.2, one as f32, rho as f32);
                place.push(x.as_vec3().extend(h));
                speed.push(Vec3::ZERO.extend((p / rho.powf(GAMMA)) as f32));
            }
        }
    }
    let pieces = Pieces {
        place,
        speed,
        mass: one as f32,
    };
    let gas = Gas::new(&card, &pieces, Law::default());
    gas.until(&card, 0.2, 8);
    let now = gas.now(&card);
    assert_eq!(now.full, 0);
    let t = now.time;
    let exact = Tube::new();
    let core: Vec<usize> = (0..now.place.len())
        .filter(|&i| now.place[i].y.abs() < 0.06 && now.place[i].z.abs() < 0.06)
        .collect();
    let at = &now.place;
    let within = |a: f64, b: f64| {
        let (a, b) = (a as f32, b as f32);
        core.iter()
            .copied()
            .filter(move |&i| at[i].x > a && at[i].x < b)
    };
    let front = exact.shock * t;
    let v = mean(within(0.0, 0.9 * front).map(|i| f64::from(now.speed[i].x)));
    let p = mean(within(0.0, 0.9 * front).map(|i| f64::from(now.dense[i].z * now.dense[i].x)));
    // The front is where the gas has half of the speed.
    let bins = 200;
    let mut place = 0.0;
    for k in 0..bins {
        let x = 0.5 * f64::from(k) / f64::from(bins);
        let v = mean(within(x, x + 0.01).map(|i| f64::from(now.speed[i].x)));
        if v > 0.5 * exact.v {
            place = x + 0.005;
        }
    }
    println!(
        "{} pieces, t = {t:.4}: speed {v:.4} (exact {:.4}), pressure {p:.4} ({:.4}), shock at {place:.4} ({front:.4})",
        gas.count, exact.v, exact.p
    );
    for k in -20..25 {
        let x = f64::from(k) * 0.02;
        println!(
            "tube {:.2} {:.4} {:.4} {:.4}",
            x + 0.01,
            mean(within(x, x + 0.02).map(|i| f64::from(now.dense[i].x))),
            mean(within(x, x + 0.02).map(|i| f64::from(now.speed[i].x))),
            mean(within(x, x + 0.02).map(|i| f64::from(now.dense[i].z * now.dense[i].x))),
        );
    }
    assert!((v / exact.v - 1.0).abs() < 0.03);
    assert!((p / exact.p - 1.0).abs() < 0.03);
    assert!((place - front).abs() < 0.02);
}

/// Sedov's blast: how much energy the gas behind the shock has, if the shock is at 1
/// and goes at 1 through gas of density 1. From the equations of the gas with
/// v = r/t V, solved from the shock inwards.
fn sedov() -> f64 {
    let g = GAMMA;
    // At the shock: density, speed, pressure.
    let mut y = [(g + 1.0) / (g - 1.0), 2.0 / (g + 1.0), 2.0 / (g + 1.0)];
    // R goes as t^(2/5), so its speed falls as R^(-3/2).
    let n = -1.5;
    let rate = |x: f64, y: [f64; 3]| {
        let [d, v, p] = y;
        // d(x) R^0, v(x) R', p(x) R'^2 put into the equations of mass, impulse and
        // entropy: three equations for d', v', p'.
        let w = v - x;
        // w d' + d v' = -2 d v / x;  w v' + p'/d = -n v;  p'/p - g d'/d = -2 n / w
        let a = -2.0 * d * v / x;
        let b = -n * v;
        let c = -2.0 * n / w;
        // d' = (a - d v')/w and p' = p (c + g d'/d)
        let v1 = (b - p / d * (c + g * a / (w * d))) / (w - g * p / (d * w));
        let d1 = (a - d * v1) / w;
        [d1, v1, p * (c + g * d1 / d)]
    };
    let steps = 200_000;
    let h = -1.0 / f64::from(steps);
    let mut x = 1.0;
    let mut sum = 0.0;
    for _ in 0..steps - 20 {
        let own = |x: f64, y: [f64; 3]| {
            (0.5 * y[0] * y[1] * y[1] + y[2] / (g - 1.0)) * 4.0 * std::f64::consts::PI * x * x
        };
        let add = |a: [f64; 3], s: f64| [0, 1, 2].map(|i| y[i] + a[i] * s);
        let k1 = rate(x, y);
        let k2 = rate(x + 0.5 * h, add(k1, 0.5 * h));
        let before = own(x, y);
        y = add(k2, h);
        x += h;
        sum += 0.5 * (before + own(x, y)) * -h;
        if y[0] < 1e-8 {
            // Nearly empty from here on, with an even pressure.
            sum += y[2] / (g - 1.0) * 4.0 / 3.0 * std::f64::consts::PI * x.powi(3);
            break;
        }
    }
    sum
}

#[test]
fn a_blast_spreads_as_it_must() {
    let card = Card::new().expect("a graphics card");
    let own = sedov();
    // E = own rho R^3 R'^2 with R = xi (E t^2 / rho)^(1/5).
    let xi = (25.0 / (4.0 * own)).powf(0.2);
    println!("Sedov's number for 5/3: {xi:.4}");
    // With 90,000 pieces the shock is so wide that it seems to be 3.7% too far out.
    let one = 1.0 / 500_000.0;
    let all: Vec<DVec3> = crystal(DVec3::splat(0.6), 1.0 / one)
        .into_iter()
        .filter(|x| x.length() < 0.6)
        .collect();
    let h = f64::from(reach(1.2, one as f32, 1.0));
    // The energy goes into the pieces within two reaches.
    let hot: Vec<bool> = all.iter().map(|x| x.length() < 2.0 * h).collect();
    let many = hot.iter().filter(|h| **h).count() as f64;
    let energy = 1.0;
    let pieces = Pieces {
        place: all.iter().map(|x| x.as_vec3().extend(h as f32)).collect(),
        speed: hot
            .iter()
            .map(|h| {
                let own = if *h { energy / (many * one) } else { 1e-6 };
                Vec3::ZERO.extend((own * (GAMMA - 1.0)) as f32)
            })
            .collect(),
        mass: one as f32,
    };
    let gas = Gas::new(&card, &pieces, Law::default());
    gas.until(&card, 0.06, 16);
    let now = gas.now(&card);
    assert_eq!(now.full, 0);
    let exact = xi * (energy * now.time.powi(2)).powf(0.2);
    // The shock is where the density, taken over thin shells, rises fastest: halfway
    // between the peak and the gas outside.
    let shells = 240;
    let wide = 0.6 / f64::from(shells);
    let mut rho = vec![(0.0, 0.0); shells as usize];
    for i in now.alive() {
        let k = (now.place[i].truncate().length() as f64 / wide) as usize;
        if k < rho.len() {
            rho[k].0 += f64::from(now.dense[i].x);
            rho[k].1 += 1.0;
        }
    }
    let rho: Vec<f64> = rho.iter().map(|r| r.0 / f64::max(r.1, 1.0)).collect();
    let peak = rho.iter().copied().fold(0.0, f64::max);
    let half = 0.5 * (1.0 + peak);
    let place = rho.iter().rposition(|r| *r > half).expect("a shock") as f64 * wide + 0.5 * wide;
    let kinetic: f64 = now
        .alive()
        .map(|i| 0.5 * one * f64::from(now.speed[i].truncate().length_squared()))
        .sum();
    let heat: f64 = now
        .alive()
        .map(|i| one * f64::from(now.dense[i].z) / (GAMMA - 1.0))
        .sum();
    println!(
        "{} pieces, t = {:.4}: shock at {place:.4} (exact {exact:.4}), peak density {peak:.2} of 4, energy {:.4} of {energy}",
        gas.count,
        now.time,
        kinetic + heat
    );
    assert!((place / exact - 1.0).abs() < 0.03);
}

/// Energy of a star by itself: motion, heat and weight.
fn energy(now: &Now, mass: f64) -> f64 {
    let all: Vec<usize> = now.alive().collect();
    let own: f64 = all
        .iter()
        .map(|&i| {
            0.5 * f64::from(now.speed[i].truncate().length_squared())
                + f64::from(now.dense[i].z) / (GAMMA - 1.0)
        })
        .sum();
    // The weight as if the star were made of shells.
    let mut r: Vec<f64> = all
        .iter()
        .map(|&i| f64::from(now.place[i].truncate().length()))
        .collect();
    r.sort_by(f64::total_cmp);
    let weight: f64 = r
        .iter()
        .enumerate()
        .map(|(k, r)| -(k as f64 + 0.5) * mass / r)
        .sum();
    (own + weight) * mass
}

#[test]
fn a_star_stays_at_rest() {
    let card = Card::new().expect("a graphics card");
    let star = Star::new();
    let pieces = star.pieces(100_000, 1.0, 1.0, 1.2);
    let law = Law {
        pull: 1.0,
        longest: 0.02,
        calm: 2.0,
        ..Default::default()
    };
    let mut gas = Gas::new(&card, &pieces, law);
    gas.until(&card, 8.0, 16);
    let mut show = vec![];
    // From here on by itself.
    gas.set(&card.queue, Law { calm: 0.0, ..law });
    for k in 0..=4 {
        gas.until(&card, 8.0 + 5.0 * f64::from(k), 16);
        let now = gas.now(&card);
        assert_eq!(now.full, 0);
        let (middle, _) = now.middle();
        let mut all: Vec<(f64, f64)> = now
            .alive()
            .map(|i| {
                (
                    f64::from((now.place[i].truncate() - middle).length()),
                    f64::from(now.dense[i].x),
                )
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let dense = mean(all[..500].iter().map(|r| r.1));
        let half = all[all.len() / 2].0;
        let most = all[all.len() * 99 / 100].0;
        let moves = mean(
            now.speed
                .iter()
                .map(|v| f64::from(v.truncate().length_squared())),
        )
        .sqrt();
        let e = energy(&now, f64::from(pieces.mass));
        println!(
            "t = {:6.2}: middle {dense:.4} ({:.4}), half within {half:.4} ({:.4}), 99% within {most:.4} ({:.4}), speed {moves:.5}, energy {e:.5}",
            now.time,
            mean((0..500).map(|i| star.within((f64::from(i) + 0.5) / 1e5).1)),
            star.within(0.5).0,
            star.within(0.99).0,
        );
        show.push((dense, half, e));
    }
    let right = mean((0..500).map(|i| star.within((f64::from(i) + 0.5) / 1e5).1));
    for s in &show {
        assert!((s.0 / right - 1.0).abs() < 0.05);
        assert!((s.0 / show[0].0 - 1.0).abs() < 0.02);
        assert!((s.1 / star.within(0.5).0 - 1.0).abs() < 0.02);
        assert!((s.2 / show[0].2 - 1.0).abs() < 0.01);
    }
}

/// By how much an orbit has turned from one closest point to the next, in degrees.
/// Its closest and farthest points are given.
fn turns(near: f64, far: f64) -> f64 {
    let mut x = DVec3::new(far, 0.0, 0.0);
    let mut v = DVec3::new(0.0, outermost(near, far, 1.0), 0.0);
    let before = kept(x, v, 1.0);
    let mut angles = vec![];
    let mut least = f64::MAX;
    let mut out = 0.0;
    while angles.len() < 2 {
        let r = x.length();
        (x, v) = fall(x, v, 0.002 * r * r.sqrt(), 1.0);
        let now = x.dot(v);
        least = least.min(x.length());
        if out < 0.0 && now >= 0.0 {
            // Where between the two it was closest.
            let back = now / v.length_squared();
            let at = x - v * back;
            angles.push(at.y.atan2(at.x));
        }
        out = now;
    }
    let after = kept(x, v, 1.0);
    assert!((after.0 / before.0 - 1.0).abs() < 1e-8);
    assert!((after.1.z / before.1.z - 1.0).abs() < 1e-8);
    assert!((least / near - 1.0).abs() < 1e-3, "{least} for {near}");
    (angles[1] - angles[0])
        .rem_euclid(std::f64::consts::TAU)
        .to_degrees()
}

#[test]
fn orbits_turn_as_relativity_says() {
    // The Sun's radius over GM/c^2 of a million Suns, by Bonnerot et al.'s 47 for 100.
    let tide = 100.0 * 695_700.0 / 1.476_625e6;
    for (beta, e, right) in [(5.0, 0.8, 89.7), (1.0, 0.8, 13.5)] {
        let near = tide / beta;
        let own = turns(near, near * (1.0 + e) / (1.0 - e));
        println!("closest at {near:.2}: turns by {own:.2} degrees, Bonnerot et al. say {right}");
        assert!((own - right).abs() < 0.2);
    }
}

/// Close to the hole a push changes a body's energy by the work it does, and its
/// angular momentum by its torque. Before 24 December 2026 it was added to the speed as it
/// is, and shocks at 9 GM/c^2 cost 1.6 times as much motion as they made heat.
#[test]
fn a_push_near_the_hole_does_its_work() {
    let x = DVec3::new(6.0, 3.0, 1.0);
    let v = DVec3::new(-0.2, 0.3, 0.05);
    for push in [
        DVec3::new(1.0, 0.0, 0.0),
        DVec3::new(0.3, -0.5, 0.8),
        DVec3::new(0.0, 0.0, 1.0),
    ] {
        let (small, force) = (1e-6, push);
        let (e, l) = kept(x, v, 1.0);
        let (e2, l2) = kept(x, v + given(x, force, 1.0) * small, 1.0);
        let work = v.dot(force);
        assert!(
            ((e2 - e) / small - work).abs() < 1e-5,
            "{} {work}",
            (e2 - e) / small
        );
        assert!(((l2 - l) / small - x.cross(force)).length() < 1e-5);
        assert_eq!(given(x, force, 0.0), force);
    }
}

/// The stream of the white dwarf crosses itself, heats up and is partly eaten. All in
/// all its angular momentum stays, with what the eaten gas took along.
#[test]
fn a_crossing_stream_keeps_its_angular_momentum() {
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let mut stage = Stage::new(&card, throw, 20_000, throw.law(), (64, 64));
    let sum = |now: &Now| -> f64 {
        now.place
            .iter()
            .zip(&now.speed)
            .map(|(x, v)| {
                let (x, v) = (x.truncate().as_dvec3(), v.truncate().as_dvec3());
                kept(x, v, 1.0).1.z
            })
            .sum()
    };
    let first = sum(&stage.gas.now(&card));
    stage.go(&card, 2900.0);
    let now = stage.gas.now(&card);
    let off = sum(&now) / first - 1.0;
    println!("{} eaten, angular momentum off by {off:.5}", now.eaten);
    assert!(now.eaten > 0);
    assert!(off.abs() < 2e-3);
}

/// Heat that shocks have made for each unit of mass, by a moment.
fn heat_made(card: &Card, einstein: f64, pressure: bool, moments: &[f64]) -> Vec<f64> {
    let throw = Throw {
        einstein,
        ..Throw::dwarf()
    };
    let law = Law {
        pressure,
        pull: if pressure { 1.0 } else { 0.0 },
        ..throw.law()
    };
    let mut stage = Stage::new(card, throw, 20_000, law, (64, 64));
    let one = |t: &f64| {
        stage.go(card, *t);
        let now = stage.gas.now(card);
        now.made.iter().map(|m| f64::from(*m)).sum::<f64>() / now.made.len() as f64
    };
    moments.iter().map(one).collect()
}

/// The stream crosses itself at about t = 2100, but only with Einstein's pull, and gets
/// hot there, but only if its pieces push on each other.
#[test]
fn a_stream_that_crosses_itself_gets_hot() {
    let card = Card::new().unwrap();
    // The first moment is far beyond the tearing: on the way the star must have kept
    // its own weight until it was torn, or it is hot already.
    let gas = heat_made(&card, 1.0, true, &[1500.0, 2100.0, 2651.0]);
    let newton = heat_made(&card, 0.0, true, &[2651.0]);
    let alone = heat_made(&card, 1.0, false, &[2651.0]);
    println!("heat made: {gas:?}, with Newton's pull {newton:?}, without a push {alone:?}");
    assert!(gas[0] < 1e-5);
    assert!(gas[2] - gas[1] > 5.0 * gas[1]);
    assert!(newton[0] < 0.1 * gas[2]);
    assert!(alone[0] < 1e-3 * gas[2]);
}

/// A smooth stream that comes back past the hole is no shock, though its pieces come closer
/// there: until it crosses itself friction makes next to no heat. All of that friction made
/// 50 times as much, and a wide fan of the stream (`Law::ease`).
#[test]
fn a_stream_passes_the_hole_without_friction() {
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let heat = |ease: f32| {
        let law = Law {
            ease,
            ..throw.law()
        };
        let mut stage = Stage::new(&card, throw, 20_000, law, (64, 64));
        stage.go(&card, 1950.0);
        let now = stage.gas.now(&card);
        now.made.iter().map(|m| f64::from(*m)).sum::<f64>() / now.made.len() as f64
    };
    let (ours, all) = (heat(throw.law().ease), heat(0.0));
    println!("heat made before the crossing: {ours:e}, with all friction {all:e}");
    assert!(ours < 0.05 * all);
}

/// Pause, again, and the switch between gas and no gas, as the window uses them.
#[test]
fn the_show_can_be_paused_and_begun_again() {
    let card = Card::new().unwrap();
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let size = (64, 64);
    let to = card.device.create_texture(&wgpu::TextureDescriptor {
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
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = to.create_view(&Default::default());
    let mut show = Show::new(&card, 5_000, format);
    show.fast = 4.0;
    let run = |show: &mut Show, pictures: u32| {
        for _ in 0..pictures {
            show.frame(&card, 1.0 / 60.0, &view, size, |_| {});
        }
    };
    let middle = |show: &Show| show.gas.now(&card).middle().0;
    let first = middle(&show);
    run(&mut show, 200);
    // 3.3 seconds, 4 times faster than life. The gas keeps up.
    let (time, there) = (show.time, middle(&show));
    println!("t {time:.1}, the gas at {:.1}", show.done);
    assert!(time > 150.0 && (show.done - time).abs() < 8.0);
    assert!((there - first).length() > 10.0);
    show.paused = true;
    run(&mut show, 20);
    assert_eq!(show.time, time);
    assert_eq!(middle(&show), there);
    show.paused = false;
    show.pushes = false;
    show.again(&card);
    assert_eq!((show.time, show.done), (0.0, 0.0));
    assert!((middle(&show) - first).length() < 1e-3);
    run(&mut show, 200);
    assert!(!show.gas.law.pressure && show.time > 150.0);
    // The same way without gas: the star's middle falls as before.
    let late = (show.done - time) as f32;
    assert!((middle(&show) - there).length() < 0.5 * late.abs() + 1.0);
}

/// Far from the hole light is bent by 4/b, and a bit more.
#[test]
fn light_is_bent_as_einstein_says() {
    let far = 2000.0;
    let table = bent(far);
    let edge = shadow(far);
    let mut worst = 0.0f64;
    for i in 0..SKY {
        let x = 1e-5 * ((PI / edge) / 1e-5).powf(i as f64 / (SKY - 1) as f64);
        let psi = edge * (1.0 + x);
        let b = psi.sin() * far / (1.0 - 2.0 / far).sqrt();
        // Those behind the eye do not come past the hole.
        if psi > 0.5 * PI || !(100.0..400.0).contains(&b) {
            continue;
        }
        // Straight on it would come from PI - psi around. Second order in 1/b, and
        // the part of the way behind the eye is missing.
        let own = f64::from(table[2 * ANGLES * RADII + i]) - (PI - psi);
        let whole = 4.0 / b + 15.0 * PI / 4.0 / (b * b);
        worst = worst.max((own / whole - 1.0).abs());
    }
    println!("bending off by {worst:.4} of itself at most");
    assert!(worst < 0.02);
}
