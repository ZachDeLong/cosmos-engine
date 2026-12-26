//! What the graphics card itself says: single rays, the outline of the shadow,
//! and the colours of a finished picture.

use super::hole::{Came, Disc, Hole, Seen, light, walk_double};
use super::{RAYS, Set, Stand, all, around, came, chance, line, stands};
use cosmos_reference::kerr::{Kerr, Origin};
use glam::DVec3;
use std::f64::consts::PI;
use std::fmt::Write as _;

struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    hole: Hole,
}

impl Card {
    fn new(set: &Set, map: Option<u32>) -> Self {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let adapter =
            cubecl::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            }))
            .expect("a Vulkan card");
        let (device, queue) =
            cubecl::future::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_limits: adapter.limits(),
                ..Default::default()
            }))
            .expect("a device");
        let about = adapter.get_info();
        eprintln!("{}", about.name);
        let text = format!("{} · {} {}\n", about.name, about.driver, about.driver_info);
        set.write("card.txt", &text);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        // The window's own size of the disc's map, unless it does not matter.
        let quick = about.device_type == wgpu::DeviceType::DiscreteGpu;
        let map = map.unwrap_or(if quick { 4096 } else { 1024 });
        let hole = Hole::new(&device, &queue, format, map);
        Self {
            device,
            queue,
            hole,
        }
    }

    /// What the card says of the ray in the middle of each pixel.
    fn probe(&mut self, seen: &Seen, size: (u32, u32)) -> Vec<[f32; 8]> {
        let (device, queue) = (&self.device, &self.queue);
        let mut enc = device.create_command_encoder(&Default::default());
        self.hole
            .look(device, queue, &mut enc, seen, None, size, (0, 1));
        queue.submit([enc.finish()]);
        self.hole.probe(device, queue, size)
    }

    /// The finished picture as bytes, four a pixel.
    fn picture(&mut self, seen: &Seen, size: (u32, u32)) -> Vec<u8> {
        let (device, queue) = (&self.device, &self.queue);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut enc = device.create_command_encoder(&Default::default());
        self.hole
            .look(device, queue, &mut enc, seen, None, size, (0, 1));
        let view = texture.create_view(&Default::default());
        self.hole.develop(device, queue, &mut enc, &view, size, 1.0);
        let row = (size.0 * 4).next_multiple_of(256);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        queue.submit([enc.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = buffer.slice(..).get_mapped_range().expect("mapped");
        data.chunks(row as usize)
            .flat_map(|r| &r[..size.0 as usize * 4])
            .copied()
            .collect()
    }
}

const SIZE: (u32, u32) = (640, 360);

/// How long the card takes for a whole frame of one look, with the disc painted anew
/// and developed, 2560 x 1440 (on built-in graphics 0.4 of that along each side, as
/// the window does it): the window's own views, and eyes by chance.
pub fn pace(set: &Set) {
    let mut card = Card::new(set, None);
    let quick = card.hole.finely() > 2048;
    let size = if quick { (2560, 1440) } else { (1024, 576) };
    let stand = |a, r, above: f64, tan| {
        let stand = Stand {
            a,
            r,
            theta: (90.0 - above).to_radians(),
            round: 3.5,
            speed: [0.0; 3],
        };
        (stand, tan)
    };
    let mut views = vec![];
    for a in [0.0, 0.6, 0.998] {
        views.push(stand(a, 36.0, 7.0, 0.344));
        views.push(stand(a, 12.0, 20.0, 0.6));
        views.push(stand(a, 3.2, 30.0, 0.75));
        views.push(stand(a, 300.0, 11.0, 0.344));
        views.push(stand(a, 30.0, 60.0, 0.344));
    }
    let mut own = stands(set, set.pick(10, 45));
    own.retain(|s| s.0.r < 200.0);
    views.extend(own);
    let texture = card.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut csv = String::from("a,r,theta,tan,accurate,median,late\n");
    for (stand, tan) in views {
        for accurate in [true, false] {
            card.hole.disc = Disc::default();
            card.hole.disc.spin.a = stand.a;
            let mut seen = stand.seen(tan);
            // As in the window.
            (seen.accurate, seen.camera) = (accurate, true);
            seen.white = card.hole.disc.meter(&seen, 16.0 / 9.0);
            let mut took = vec![];
            for k in 0..if quick { 40 } else { 12 } {
                seen.time = 400.0 + 0.2 * f64::from(k);
                let begun = std::time::Instant::now();
                let (device, queue) = (&card.device, &card.queue);
                let mut enc = device.create_command_encoder(&Default::default());
                card.hole
                    .look(device, queue, &mut enc, &seen, None, size, (0, 1));
                card.hole.develop(device, queue, &mut enc, &view, size, 1.0);
                queue.submit([enc.finish()]);
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("poll");
                took.push(begun.elapsed().as_secs_f64() * 1e3);
            }
            took.sort_by(f64::total_cmp);
            let (n, a) = (took.len(), stand.a);
            let _ = writeln!(
                csv,
                "{a},{},{},{tan},{accurate},{:.3},{:.3}",
                stand.r,
                stand.theta,
                took[n / 2],
                took[n * 9 / 10]
            );
        }
    }
    set.write("pace.csv", &csv);
}

/// Not a part of the study: what the length of the steps and the number of more rays
/// cost, for some of the views that take longest.
pub fn tune(set: &Set) {
    let mut card = Card::new(set, None);
    let quick = card.hole.finely() > 2048;
    let size = if quick { (2560, 1440) } else { (1024, 576) };
    let hard = [
        (0.276_301, 5.297_48, 2.038_17, 1.6),
        (0.998, 18.589_2, 2.394_64, 0.753_124),
        (0.199_764, 22.514_7, 0.703_751, 0.621_577),
        (0.0, 14.145_4, 1.227_32, 0.989_724),
        (0.6, 36.0, 1.448_62, 0.344),
    ];
    let mut csv = String::from("a,r,accurate,fine,more,dense,median\n");
    for (a, r, theta, tan) in hard {
        let stand = Stand {
            a,
            r,
            theta,
            round: 3.5,
            speed: [0.0; 3],
        };
        for accurate in [true, false] {
            for (fine, more, dense) in [
                (1.0, 7, 50.0),
                (1.0, 4, 50.0),
                (1.5, 7, 50.0),
                (1.5, 4, 50.0),
                (2.0, 4, 50.0),
                (1.5, 0, 50.0),
                (1.5, 0, 0.0),
            ] {
                card.hole.disc = Disc::default();
                card.hole.disc.dense = dense;
                card.hole.disc.spin.a = a;
                let mut seen = stand.seen(tan);
                (seen.accurate, seen.fine, seen.more) = (accurate, fine, more);
                seen.white = 1e10;
                let mut took = vec![];
                for k in 0..if quick { 24 } else { 8 } {
                    // Without the painting of the disc after the first.
                    let begun = std::time::Instant::now();
                    let (device, queue) = (&card.device, &card.queue);
                    let mut enc = device.create_command_encoder(&Default::default());
                    card.hole
                        .look(device, queue, &mut enc, &seen, None, size, (k, 100));
                    queue.submit([enc.finish()]);
                    device
                        .poll(wgpu::PollType::wait_indefinitely())
                        .expect("poll");
                    took.push(begun.elapsed().as_secs_f64() * 1e3);
                }
                took.sort_by(f64::total_cmp);
                let half = took[took.len() / 2];
                let _ = writeln!(csv, "{a},{r},{accurate},{fine},{more},{dense},{half:.2}");
            }
        }
    }
    set.write("tune.csv", &csv);
}

/// The direction of a pixel's middle.
fn sight(tan: f64, x: u32, y: u32) -> DVec3 {
    let (wide, high) = (f64::from(SIZE.0), f64::from(SIZE.1));
    DVec3::new(
        (2.0 * (f64::from(x) + 0.5) / wide - 1.0) * tan * wide / high,
        (1.0 - 2.0 * (f64::from(y) + 0.5) / high) * tan,
        1.0,
    )
}

fn some_pixel(seed: u64, view: usize, i: usize) -> (u32, u32) {
    let c = |j: u64| chance(seed, 1_000_000 * view as u64 + 10 * i as u64 + j);
    let to = |c: f64, n: u32| (c * f64::from(n)) as u32;
    (to(c(0), SIZE.0), to(c(1), SIZE.1))
}

pub fn on_card(set: &Set) {
    let mut card = Card::new(set, Some(512));
    single_rays(set, &mut card);
    shadows(set, &mut card);
    colours(set, &mut card);
    seams(set, &mut card);
}

/// Added after run 3, which passed and yet showed a dark line where the near edge of
/// the disc lies in front of its own lower image. How much darker is a pixel than both
/// four above and four below it, in steps of 255 of the bare picture?
fn seams(set: &Set, card: &mut Card) {
    let mut out = String::new();
    let (wide, high) = SIZE;
    for a in set.spins() {
        for tilt in set.pick([80.0, 85.0], [77.0, 83.0]) {
            card.hole.disc = Disc {
                stains: (0.0, 0.0),
                ..Disc::default()
            };
            card.hole.disc.spin.a = a;
            let stand = Stand {
                a,
                r: 36.0,
                theta: f64::to_radians(tilt),
                round: 1.0,
                speed: [0.0; 3],
            };
            let mut seen = stand.seen(0.344);
            (seen.accurate, seen.camera, seen.sky) = (true, false, 0.0);
            seen.white = card.hole.disc.meter(&seen, 16.0 / 9.0);
            let picture = card.picture(&seen, SIZE);
            let green = |x: u32, y: u32| i32::from(picture[(4 * (y * wide + x) + 1) as usize]);
            let (mut most, mut places) = (0, 0);
            for x in wide / 2 - 60..wide / 2 + 60 {
                let end = (high / 2..high).rev().find(|y| green(x, *y) > 40);
                for y in high / 2 + high / 12..end.unwrap_or(0).saturating_sub(6) {
                    let beside = green(x, y - 4).min(green(x, y + 4));
                    if beside > 40 {
                        most = most.max(beside - green(x, y));
                        places += 1;
                    }
                }
            }
            let _ = writeln!(
                out,
                "{{\"a\":{a},\"tilt\":{tilt},\"darker\":{most},\"places\":{places}}}"
            );
        }
    }
    set.write("seams.jsonl", &out);
}

/// Rays on the card against the reference.
fn single_rays(set: &Set, card: &mut Card) {
    let seed = set.pick(31, 6063);
    let mut csv = String::from(RAYS);
    for (view, (stand, tan)) in stands(set, set.pick(8, 24)).into_iter().enumerate() {
        card.hole.disc.spin.a = stand.a;
        card.hole.disc.outer = 30.0;
        let mut seen = stand.seen(tan);
        seen.accurate = true;
        let answers = card.probe(&seen, SIZE);
        let eye = stand.eye();
        let disc = Some((eye.spin.last_circle(), 30.0));
        // The probe counts the disc's time from that of its map.
        let zero = stand.clocks()[0] + card.hole.painted();
        let lines = all(set.pick(200, 400), |i| {
            let (x, y) = some_pixel(seed, view, i);
            let d = sight(tan, x, y);
            let start = stand.reference(d);
            let want = came(Kerr { a: stand.a }.trace(start, disc, 1e-12).0, -start[4]);
            // In pixels of 1440 lines.
            let next = around(d, 2.0 * tan / 1440.0)
                .map(|d| walk_double(&eye, disc, stand.clocks(), d, 0.5));
            let a = answers[(y * SIZE.0 + x) as usize].map(f64::from);
            let got = match a[0] as i32 {
                1 => Came::Disc {
                    order: a[7] as u32,
                    r: 1.0 / a[1],
                    azimuth: a[3].atan2(a[2]),
                    when: zero - a[4] / eye.spin.turning(1.0 / a[1]),
                    shift: a[5],
                    slant: a[6],
                },
                2 => Came::Sky(DVec3::new(a[1], a[2], a[3]), 1.0 / a[4]),
                _ => Came::Hole,
            };
            line("card", view, &want, &got, &next)
        });
        csv += &lines.concat();
    }
    set.write("card.csv", &csv);
}

/// The shadow, pixel by pixel, against Bardeen's outline.
fn shadows(set: &Set, card: &mut Card) {
    let mut out = String::new();
    let n = 1200u32;
    card.hole.disc = Disc {
        dense: 0.0,
        ..Disc::default()
    };
    for a in set.spins() {
        for tilt in set.tilts() {
            for r in set.pick([1000.0, 8.0], [2000.0, 12.0]) {
                card.hole.disc.spin.a = a;
                let stand = Stand {
                    a,
                    r,
                    theta: tilt.to_radians(),
                    round: 0.4,
                    speed: [0.0; 3],
                };
                let edge = outline(a, r, stand.theta, 6000);
                let flat: Vec<_> = edge.iter().map(|d| (d.x / d.z, d.y / d.z)).collect();
                let tan = 1.2 * flat.iter().map(|d| d.0.hypot(d.1)).fold(0.0, f64::max);
                let half = f64::from(n) / 2.0;
                let corners: Vec<(f64, f64)> = flat
                    .iter()
                    .map(|d| (half + d.0 / tan * half, half - d.1 / tan * half))
                    .collect();
                let answers = card.probe(&stand.seen(tan), (n, n));
                let black = |x: u32, y: u32| answers[(y * n + x) as usize][0] == 0.0;
                let result = compare(corners, black, n);
                let _ = writeln!(out, "{{\"a\":{a},\"tilt\":{tilt},\"r\":{r},{result}}}");
            }
        }
    }
    set.write("shadow.jsonl", &out);
}

/// Direction of the edge of the shadow for an eye without angular momentum at any
/// distance outside of all circles of light: right, up, ahead. From the light that
/// is held at a radius (Bardeen).
fn outline(a: f64, r: f64, theta: f64, n: usize) -> Vec<DVec3> {
    // Bardeen's formula divides by the spin.
    let a = a.max(1e-5);
    let (st, ct) = theta.sin_cos();
    let sigma = r * r + a * a * ct * ct;
    let delta = r * r - 2.0 * r + a * a;
    let big = (r * r + a * a).powi(2) - a * a * delta * st * st;
    let (lapse, omega) = ((sigma * delta / big).sqrt(), 2.0 * a * r / big);
    let around = (big / sigma).sqrt() * st;
    let edge = Kerr { a }.shadow_edge(theta, n);
    let one = |(alpha, beta): (f64, f64)| {
        // Back to what stays the same along the light, and to the eye's own frame.
        let l = -alpha * st;
        let q = beta * beta + ct * ct * (l * l / (st * st) - a * a);
        let p = r * r + a * a - a * l;
        let out = (p * p - delta * (q + (l - a) * (l - a))).max(0.0).sqrt();
        let energy = (1.0 - omega * l) / lapse;
        // Seen against its way.
        DVec3::new(
            -l / around,
            beta / sigma.sqrt(),
            out / (delta * sigma).sqrt(),
        ) / energy
    };
    edge.into_iter().map(one).collect()
}

/// Which pixels are black, against the inside of an outline.
fn compare(mut round: Vec<(f64, f64)>, black: impl Fn(u32, u32) -> bool, n: u32) -> String {
    let m = round.len();
    let middle = round.iter().fold((0.0, 0.0), |s, c| {
        (s.0 + c.0 / m as f64, s.1 + c.1 / m as f64)
    });
    // It comes in two halves. Put them into a round.
    let turn = |c: &(f64, f64)| (c.1 - middle.1).atan2(c.0 - middle.0);
    round.sort_by(|p, q| turn(p).total_cmp(&turn(q)));
    let mut area = 0.0;
    let mut sides: Vec<Vec<f64>> = vec![vec![]; n as usize];
    for k in 0..m {
        let (p, q) = (round[k], round[(k + 1) % m]);
        area += 0.5 * (p.0 * q.1 - q.0 * p.1);
        let (low, high) = if p.1 < q.1 { (p, q) } else { (q, p) };
        let mut y = (low.1 - 0.5).ceil().max(0.0) as u32;
        while y < n && f64::from(y) + 0.5 < high.1 {
            let t = (f64::from(y) + 0.5 - low.1) / (high.1 - low.1);
            sides[y as usize].push(low.0 + t * (high.0 - low.0));
            y += 1;
        }
    }
    let far = |x: f64, y: f64| {
        let one = |k: usize| {
            let (p, q) = (round[k], round[(k + 1) % m]);
            let (ex, ey) = (q.0 - p.0, q.1 - p.1);
            let long = (ex * ex + ey * ey).max(1e-300);
            let t = (((x - p.0) * ex + (y - p.1) * ey) / long).clamp(0.0, 1.0);
            (x - p.0 - t * ex).hypot(y - p.1 - t * ey)
        };
        (0..m).map(one).fold(f64::MAX, f64::min)
    };
    let (mut wrong, mut worst, mut dark) = (0, 0f64, 0u32);
    for y in 0..n {
        for x in 0..n {
            let at = f64::from(x) + 0.5;
            let inside = sides[y as usize].iter().filter(|e| **e < at).count() % 2 == 1;
            let got = black(x, y);
            dark += u32::from(got);
            if got != inside {
                wrong += 1;
                worst = worst.max(far(at, f64::from(y) + 0.5));
            }
        }
    }
    let radius = |area: f64| (area / PI).sqrt();
    format!(
        "\"wrong\":{wrong},\"farthest\":{worst:.4},\"radius\":{:.3},\"known_radius\":{:.3}",
        radius(f64::from(dark)),
        radius(area.abs())
    )
}

/// Colours and brightness: the picture of the accurate look, without the disc's
/// texture, and what the reference says of the same rays.
fn colours(set: &Set, card: &mut Card) {
    let mut csv = String::from("view,a,suns,share,white,x,y,red,green,blue,r,energy,slant,edge\n");
    let views = set.pick(
        vec![(0.3, 1e9, 0.1, 25.0, 70.0), (0.9, 6.5e9, 1e-5, 40.0, 80.0)],
        vec![
            (0.0, 1e8, 0.05, 30.0, 60.0),
            (0.7, 1e9, 0.1, 36.0, 83.0),
            (0.95, 6.5e9, 7e-6, 36.0, 83.0),
            (0.998, 21.2, 0.02, 20.0, 45.0),
        ],
    );
    let outer = 25.0;
    for (view, (a, suns, share, r, tilt)) in views.into_iter().enumerate() {
        card.hole.disc = Disc {
            outer,
            stains: (0.0, 0.0),
            matter: light::Matter {
                suns,
                fed: light::Fed::Eddington(share),
            },
            ..Disc::default()
        };
        card.hole.disc.spin.a = a;
        let stand = Stand {
            a,
            r,
            theta: f64::to_radians(tilt),
            round: 1.0,
            speed: [0.0; 3],
        };
        let mut seen = stand.seen(0.4);
        // The light itself: the camera comes after it and has no part in this.
        (seen.accurate, seen.camera, seen.more) = (true, false, 0);
        seen.white = card.hole.disc.meter(&seen, 16.0 / 9.0);
        let picture = card.picture(&seen, SIZE);
        let inner = stand.eye().spin.last_circle();
        let lines = all(set.pick(400, 800), |i| {
            let (x, y) = some_pixel(set.pick(36, 6068), view, i);
            let at = |d: DVec3| {
                let start = stand.reference(d);
                match (Kerr { a }).trace(start, Some((inner, outer)), 1e-12).0 {
                    Origin::Disc {
                        order,
                        r,
                        energy,
                        slant,
                        ..
                    } => Some((order, r, energy, slant)),
                    _ => None,
                }
            };
            let d = sight(0.4, x, y);
            let Some((order, r, energy, slant)) = at(d) else {
                return String::new();
            };
            let next = around(d, 0.8 / 360.0);
            let edge = next.iter().any(|d| at(*d).is_none_or(|o| o.0 != order));
            let p = &picture[4 * (y * SIZE.0 + x) as usize..][..3];
            format!(
                "{view},{a},{suns},{share},{},{x},{y},{},{},{},{r},{energy},{slant},{}\n",
                seen.white,
                p[0],
                p[1],
                p[2],
                u8::from(edge)
            )
        });
        csv += &lines.concat();
    }
    set.write("colours.csv", &csv);
}
