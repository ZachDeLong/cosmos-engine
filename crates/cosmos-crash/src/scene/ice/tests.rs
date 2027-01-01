//! Balls and slabs whose contents are known, by the bounds of research/notes/ice-look.md,
//! section 4, points 3 to 9.

use super::*;
use crate::crash::Heap;
use crate::world::Piece;

/// The larger moon's radius, in Earths, and that of a piece: some 100,000 for both moons.
const RADIUS: f64 = 0.12;
const ONE: f64 = 6.0e-9;
const SIDE: u32 = 256;

/// One test at a time has the card.
fn turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What is set up: pieces of rock and of ice where they lie, and what is seen of it.
struct Set {
    rock: Vec<DVec3>,
    ice: Vec<DVec3>,
    /// The middle of the second moon, and how large it is. All that lies in it came with it.
    second: Option<(DVec3, f64)>,
    /// Days since the hit.
    days: f64,
    /// Where the Sun is, in degrees around and above; and the eye, which looks at the middle.
    sun: (f64, f64),
    eye: (f64, f64),
    far: f64,
}

impl Set {
    fn new(rock: Vec<DVec3>, ice: Vec<DVec3>) -> Self {
        Self {
            rock,
            ice,
            second: None,
            days: 0.1,
            sun: (-90.0, 0.0),
            eye: (-90.0, 0.0),
            far: 9.0 * RADIUS,
        }
    }
}

/// How far apart pieces of ice lie at rest.
fn lump() -> f64 {
    let stuff = Stuff::Tables;
    (ONE * stuff.ratio(Made::Ice) / (Made::Ice.matter().rest() / DENSE)).cbrt()
}

/// Places in a box around the middle, `apart` from each other and a little out of line.
fn filled(half: DVec3, apart: f64) -> Vec<DVec3> {
    let n = (half / apart).ceil().as_ivec3();
    let mut dice = 7u64;
    let mut roll = || {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(9);
        (dice >> 40) as f64 / (1u64 << 24) as f64 - 0.5
    };
    let mut all = Vec::new();
    for x in -n.x..=n.x {
        for y in -n.y..=n.y {
            for z in -n.z..=n.z {
                let off = DVec3::new(roll(), roll(), roll()) * 0.3;
                let at = (DVec3::new(x.into(), y.into(), z.into()) + off) * apart;
                if (at.abs() - half).max_element() <= 0.0 {
                    all.push(at);
                }
            }
        }
    }
    all
}

/// The picture of it: light, and how much it covers, for each pixel.
fn picture(card: &Card, set: &Set) -> Vec<Vec4> {
    let scene = drawn(card, set, true);
    let targets = scene.targets.as_ref().expect("drawn");
    lines(card, &targets.hdr)
}

/// After its picture was drawn, `inside` that of the planets or by itself.
fn drawn(card: &Card, set: &Set, inside: bool) -> Scene {
    let places: Vec<DVec3> = set.rock.iter().chain(&set.ice).copied().collect();
    let heap = Heap {
        pieces: (places.iter())
            .map(|&x| Piece {
                x,
                v: DVec3::ZERO,
                u: 1e-6,
                h: 2.0 * lump(),
            })
            .collect(),
        iron: 0,
        ice: set.rock.len(),
        one: ONE,
        theia: places
            .iter()
            .map(|&x| set.second.is_some_and(|(y, r)| (x - y).length() < 1.01 * r))
            .collect(),
        stuff: Stuff::Tables,
    };
    let gas = heap.gas(card);
    let mut scene = Scene::new(card, wgpu::TextureFormat::Rgba8UnormSrgb, places.len());
    let recipe = Recipe::new(3.9e-4, 0.0, 0.66);
    scene.begin(card, &heap, &[recipe, recipe]);
    let ball = Body {
        radius: RADIUS,
        ..Default::default()
    };
    let (x, radius) = set.second.unwrap_or((DVec3::splat(50.0), 0.0));
    let other = Body {
        x,
        radius,
        ..Default::default()
    };
    scene.bodies(card, &[ball, other]);
    let size = (SIDE, SIDE);
    let globes = texture(card, SIDE, SIDE, HDR);
    let mut encoder = card.device.create_command_encoder(&Default::default());
    pass(&mut encoder, &[&globes], true);
    scene.wide = [RADIUS as f32; 2];
    scene.inside = inside.then(|| Inside {
        globes,
        maps: [None, None],
        at: At {
            shows: 1.0,
            under: 0.0,
            days: set.days,
            from_sun: 9.5 * AU_KM,
            hit: DVec3::X,
            home: [DVec3::X, DVec3::Y, DVec3::Z],
            ..Default::default()
        },
    });
    let style = Style {
        sun: set.sun,
        bright_sun: 1.0,
        ..Default::default()
    };
    let eye = Eye {
        to: DVec3::ZERO,
        far: set.far,
        round: set.eye.0,
        above: set.eye.1,
        aside: (0.0, 0.0),
        tilt: 0.0,
        // Its pixels are as wide as those of a picture of 1440 lines.
        open: {
            let whole = (0.5 * Eye::default().open).to_radians().tan();
            2.0 * (whole * f64::from(SIDE) / 1440.0).atan().to_degrees()
        },
        ..Default::default()
    };
    let out = texture(card, SIDE, SIDE, wgpu::TextureFormat::Rgba8UnormSrgb);
    let moment = Moment {
        time: 0.0,
        since: 1.0,
        aside: None,
    };
    scene.picture(card, &mut encoder, &gas, &moment, &eye, &style, &out, size);
    card.queue.submit([encoder.finish()]);
    scene
}

/// The numbers of a picture of sixteen bits.
fn lines(card: &Card, view: &wgpu::TextureView) -> Vec<Vec4> {
    let (wide, high) = (view.texture().width(), view.texture().height());
    let buffer = card.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 8 * u64::from(wide * high),
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = card.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        view.texture().as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8 * wide),
                rows_per_image: None,
            },
        },
        view.texture().size(),
    );
    card.queue.submit([encoder.finish()]);
    let bytes = card.read(&[&buffer]).remove(0);
    let halves: &[u16] = bytemuck::cast_slice(&bytes);
    let own = |c: &[u16]| Vec4::from_array(std::array::from_fn(|k| whole(c[k])));
    halves.chunks(4).map(own).collect()
}

/// A number of sixteen bits as one of 32.
fn whole(h: u16) -> f32 {
    let sign = if h >> 15 == 1 { -1.0 } else { 1.0 };
    let (e, m) = (i32::from(h >> 10 & 31), f32::from(h & 1023) / 1024.0);
    let own = match e {
        0 => m * (2.0f32).powi(-14),
        _ => (1.0 + m) * (2.0f32).powi(e - 15),
    };
    sign * own
}

/// The mean of the pixels up to `r` from the middle.
fn middle(all: &[Vec4], r: i32) -> Vec4 {
    let half = SIDE as i32 / 2;
    let on = |x: i32, y: i32| all[((half + y) * SIDE as i32 + half + x) as usize];
    let sum: Vec4 = (-r..r).flat_map(|y| (-r..r).map(move |x| on(x, y))).sum();
    sum / (4 * r * r) as f32
}

/// What it sends back of the light that falls on it.
fn back(c: Vec4) -> f32 {
    c.y / c.w / WHITE
}

/// A cloud with `rock` of its pieces from the rock inside, thick enough to hide all.
fn cloud(rock: f64) -> Set {
    let all = filled(DVec3::new(0.16, 0.07, 0.16), 3.0 * lump());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut due = 0.5;
    for x in all {
        due += rock;
        if due >= 1.0 {
            due -= 1.0;
            a.push(x);
        } else {
            b.push(x);
        }
    }
    Set::new(a, b)
}

/// A ball of ice or of rock, as large as the moon.
fn ball(rock: bool) -> Set {
    let half = DVec3::splat(RADIUS);
    let mut all = filled(half, lump());
    all.retain(|x| x.length() < RADIUS);
    match rock {
        true => Set::new(all, Vec::new()),
        false => Set::new(Vec::new(), all),
    }
}

fn red_over_blue(c: Vec4) -> f32 {
    c.x / c.z
}

/// Points 5, 6 and 8.
#[test]
fn a_cloud_of_ice_is_white_and_rock_makes_it_grey() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let mut out = vec![];
    for (rock, from, to) in [(0.0, 0.94, 0.99), (0.01, 0.55, 0.75), (0.1, 0.2, 0.35)] {
        let all = picture(&card, &cloud(rock));
        // All of it that covers the picture: a part would be one fold.
        let c = middle(&all, 100);
        println!(
            "{rock}: {:.3}, red over blue {:.3}, covers {:.4}",
            back(c),
            red_over_blue(c),
            c.w
        );
        // With rock it is a little too bright: its pieces are lumps, and not dust among the ice.
        if !(0.9 * from..1.1 * to).contains(&back(c)) {
            out.push((rock, back(c)));
        }
        assert!(c.w > 0.993, "a star shines through");
        if rock == 0.0 {
            assert!((0.95..1.03).contains(&red_over_blue(c)));
        }
    }
    assert!(out.is_empty(), "{out:?}");
}

/// Points 4 and 5: the ground of ice, and that of the rock from inside, in the same light.
#[test]
fn fresh_ice_is_much_brighter_than_rock() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let [ice, rock] = [false, true].map(|r| {
        let set = Set {
            sun: (-60.0, 20.0),
            ..ball(r)
        };
        middle(&picture(&card, &set), 20)
    });
    let times = back(ice) / back(rock);
    println!("{times:.2} times, red over blue {:.3}", red_over_blue(ice));
    assert!((4.0..10.0).contains(&times), "{times}");
    assert!((0.95..1.03).contains(&red_over_blue(ice)));
}

/// Point 9: thin fog of ice shines against the Sun.
#[test]
fn thin_fog_is_seen_against_the_sun() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let [near, beside] = [20.0, 90.0].map(|side| {
        let set = Set {
            // The Sun stands behind it, so many degrees aside.
            sun: (90.0 - side, 0.0),
            ..Set::new(
                Vec::new(),
                filled(DVec3::new(0.2, 0.003, 0.2), 6.0 * lump()),
            )
        };
        let c = middle(&picture(&card, &set), 60);
        let deep = -(1.0 - c.w).ln();
        println!("{side} degrees: depth {deep:.2}, {:.4}", c.y);
        assert!((0.15..0.5).contains(&deep), "{deep}");
        c.y
    });
    assert!(near > 10.0 * beside, "{} times", near / beside);
}

/// Point 7: the shadow of one moon on the other, at the touch and later, when only the pieces
/// tell where it is.
#[test]
fn a_moon_throws_a_dark_shadow_with_a_sharp_edge() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let own = ball(false).ice;
    let sun = DVec3::new(0.5, -0.866, 0.0);
    let radius = 0.6 * RADIUS;
    let second = sun * (1.9 * RADIUS) + DVec3::new(0.0, 0.0, 0.6 * RADIUS);
    let mut moon = own.clone();
    moon.retain(|x| x.length() < radius);
    let both: Vec<DVec3> = own
        .iter()
        .copied()
        .chain(moon.iter().map(|&x| x + second))
        .collect();
    for (days, most) in [(1e-4, 3.0), (0.1, 3.0)] {
        let [with, without] =
            [(both.clone(), Some((second, radius))), (own.clone(), None)].map(|(ice, second)| {
                let set = Set {
                    sun: (-60.0, 0.0),
                    eye: (-75.0, -20.0),
                    second,
                    days,
                    ..Set::new(Vec::new(), ice)
                };
                picture(&card, &set)
            });
        // Up through the middle: from the Sun into the shadow.
        let line: Vec<f32> = (0..SIDE as usize)
            .rev()
            .map(|y| {
                let k = y * SIDE as usize + SIDE as usize / 2;
                with[k].y / without[k].y.max(1e-6)
            })
            .collect();
        let dark = line[SIDE as usize / 2..]
            .iter()
            .copied()
            .fold(1.0, f32::min);
        let inside = (line.iter())
            .position(|&l| l < 0.1f32.max(1.2 * dark))
            .expect("it is there");
        let before = line[..inside].iter().rposition(|&l| l > 0.9);
        let wide = (inside - before.expect("the Sun shines there")) as f64;
        println!(
            "{days} days: {:.1}% in the shadow, edge {wide} pixels",
            100.0 * dark
        );
        assert!(dark < 0.05, "{dark}");
        assert!(wide <= most, "{wide}");
    }
}

/// While the eye moves away the box around the cloud grows as evenly, and holds all that is seen.
#[test]
fn the_box_around_ice_grows_evenly() {
    let sees = |k: i32| 0.05 * 1.01f64.powi(k);
    for k in 0..400 {
        let [now, next] = [k, k + 1].map(|k| part_of_box(sees(k), true));
        assert!((1.0..1.011).contains(&(next / now)), "{now} to {next}");
        assert!(now >= sees(k).min(1.0));
        assert!(part_of_box(sees(k), false) >= sees(k).min(1.0));
    }
}

/// Slow graphics draw fewer pixels and stretch them. Laid over a picture of its own size, a
/// layer is the same to the last bit; over a larger one it is the mean between its pixels.
#[test]
fn a_small_layer_is_stretched() {
    let _turn = turn();
    let Ok(card) = Card::new() else { return };
    let mut set = cloud(0.3);
    set.far *= 4.0;
    let scene = drawn(&card, &set, true);
    let own = lines(&card, &scene.targets.as_ref().expect("drawn").hdr);
    let some = |of: fn(&Vec4) -> bool| own.iter().any(of);
    assert!(some(|c| c.w > 0.5) && some(|c| c.w < 0.01));
    let laid = |w: u32, h: u32| {
        let out = texture(&card, w, h, HDR);
        let depth = texture(&card, w, h, wgpu::TextureFormat::Depth32Float);
        let mut encoder = card.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &out,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            scene.lay(&card, &mut pass, 1.0, (w, h));
        }
        card.queue.submit([encoder.finish()]);
        lines(&card, &out)
    };
    let off = |a: &[Vec4], b: &[Vec4]| {
        let each = a.iter().zip(b).map(|(a, b)| (*a - *b).abs().max_element());
        each.fold(0.0, f32::max)
    };
    assert_eq!(off(&laid(SIDE, SIDE), &own), 0.0);
    for (w, h) in [(2 * SIDE, 2 * SIDE), (640, 384)] {
        let between = |x: u32, y: u32| {
            let at = |x: u32, n: u32| {
                let own = (x as f32 + 0.5) * SIDE as f32 / n as f32 - 0.5;
                own.clamp(0.0, (SIDE - 1) as f32)
            };
            let (x, y) = (at(x, w), at(y, h));
            let near = |i: u32, j: u32| own[(j.min(SIDE - 1) * SIDE + i.min(SIDE - 1)) as usize];
            let (i, j) = (x as u32, y as u32);
            let above = near(i, j).lerp(near(i + 1, j), x.fract());
            let below = near(i, j + 1).lerp(near(i + 1, j + 1), x.fract());
            above.lerp(below, y.fract())
        };
        let want: Vec<Vec4> = (0..h)
            .flat_map(|y| (0..w).map(move |x| between(x, y)))
            .collect();
        let most = own.iter().map(|c| c.max_element()).fold(0.0, f32::max);
        let off = off(&laid(w, h), &want) / most;
        println!("{w} x {h}: off by {off} of the brightest");
        assert!(off < 2e-3, "{w} x {h}: {off}");
    }
}

/// Whoever looks elsewhere while moons of ice break has them drawn out of sight. That ended the
/// program: it was half ice and half rock.
#[test]
fn ice_out_of_sight_does_not_end_the_program() {
    let _turn = turn();
    let Ok(card) = Card::new() else { return };
    drawn(&card, &cloud(0.3), false);
    card.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the card is there");
}
